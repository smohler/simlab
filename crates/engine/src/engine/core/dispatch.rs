//! DISPATCH and completion (rebuild slice 5a2, ENGINE_PLAN 1.2 events a and d, 1.5).
//!
//! **Dispatch.** After an instant's events and admissions, every idle instrument with someone
//! waiting asks the rule's discipline (`Session::pick`) whom to serve, in node-id order. The
//! failure draw comes next (`failure.rs`), for a PROCESSING step only: storage, measurement and
//! disposal never draw, as in the old walk (S-61); only a service that is not refused at the door is
//! submitted, and only then does `on_start` fire, so a refused pick leaves no trace in the rule
//! (beyond `on_withdraw`, which tells a queue-counting rule the entry left its queue unserved).
//! The operation goes to the port with `transit` 0 (the plate already travelled, before it
//! queued; `from` names that leg) and `earliest_start` now: nothing is booked ahead of the clock.
//!
//! **Hours.** Outside the lab's hours (`Parameters::hours`) nobody starts a new experiment: its first
//! visit waits, and an `Open` event brings the next dispatch. An experiment already under way runs
//! on overnight on the lab's automation, every later step of it starting as it would by day, except
//! on an instrument that keeps hours of its own (`ops/hours.rs`). A step HELD in place (`hold.rs`)
//! starts all the same, since its plate is already in the instrument. Routing, transit, admission
//! and repairs go on. The failure draw is at the start, so it waits with it.
//!
//! **Service time.** The device is told the planned minutes, except where the time is drawn at the
//! visit (`served_minutes`): a step whose file states a distribution, which runs its own draw on
//! any instrument; an instrument whose own time is a distribution; or a stage a file left
//! unstated, which takes the instrument's own time as the old walk did.
//!
//! **Completion.** The instrument is idle again; `on_complete` reports the REAL minutes the
//! device held it (`end - start`), which also accrue to the experiment's `served_minutes`. The
//! visit is recorded, the plan advances (`Track`), and whatever that makes due is carried out.

use super::entry::{Entry, NodeId, Visit};
use super::servers::ServerState;
use super::state::Core;
use super::views::LabState;
use crate::engine::experiment_seed;
use crate::scheduler::{PickCtx, Served};
use crate::transport::{Completion, Operation};
use rand::SeedableRng;
use rand::rngs::StdRng;

/// "SERV". Owned by the draws of instruments whose own time is a distribution.
pub const SERVE_SEED_SALT: u64 = 0x53_45_52_56;
/// "STEP". Owned by the draws of a file's steps whose `duration` is a distribution: a stream of
/// its own, so a file of fixed durations draws from `SERVE_SEED_SALT` exactly what it did.
pub const STEP_SEED_SALT: u64 = 0x53_54_45_50;
/// 2^64 / phi: scatters the (step, plate) key before it meets the experiment's seed.
const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

impl Core<'_> {
    /// Serve every idle instrument that has someone waiting and may start now. True if any was.
    pub(super) fn dispatch_all(&mut self) -> bool {
        let nodes = self.servers.dispatchable();
        let mut served = false;
        for &n in &nodes {
            if self.servers.list[n].dispatchable() {
                served |= self.dispatch(n);
            }
        }
        served
    }

    /// Serve `node` now if it is open and may start someone (`ops/hours.rs`); else wake it later.
    fn dispatch(&mut self, n: NodeId) -> bool {
        let hours = self.hours_of(n);
        if !hours.is_open(self.now) && !self.runs_on(n) {
            self.reopen(n, hours.next_open(self.now));
            return false;
        }
        if self.filling(n) || !self.may_load(n) {
            return false;
        }
        let Some(i) = self.pick(n) else {
            let later = self.after_close(n);
            self.reopen(n, later);
            return false;
        };
        let entry = self.servers.list[n].take(i);
        self.serve(n, entry);
        true
    }

    /// The rule's pick at `node` among the entries it may start (`Core::startable`): an index
    /// into its queue, or `None` when it may start none.
    pub(super) fn pick(&mut self, node: NodeId) -> Option<usize> {
        let may = self.handed(node, self.startable(node));
        if may.is_empty() {
            return None;
        }
        let carriers = self.carrier_views();
        let lab = LabState { graph: self.graph, servers: &self.servers, layout: &self.layout, carriers: &carriers };
        let queue = &self.servers.list[node].queue;
        let subset: Vec<_> = may.iter().map(|&i| queue[i]).collect();
        let waiting = if subset.len() == queue.len() { queue.as_slice() } else { subset.as_slice() };
        let ctx = PickCtx { now: self.now, node, incumbent: self.incumbent[node], waiting, exps: &self.exps, lab: &lab };
        let i = self.session.pick(&ctx, &mut self.rng);
        assert!(i < waiting.len(), "the rule picked entry {i} of a queue of {} at node {node}", waiting.len());
        Some(may[i])
    }

    /// Start `entry` at `node` now, unless the instrument fails at the door; with the riders a
    /// batch instrument takes along and the setup it pays (`ops/batch.rs`, `ops/setup.rs`).
    pub(super) fn serve(&mut self, node: NodeId, entry: Entry) {
        if entry.visit == Visit::Process && self.fails(node, entry.exp) {
            self.session.on_withdraw(&entry, node, self.now);
            return self.failed(node, entry, self.now);
        }
        let riders = self.riders(node, &entry);
        let (duration, planned) = self.run_minutes(node, &entry, &riders);
        let measuring = entry.visit == Visit::Measure;
        let op = Operation { node, from: entry.from, transit: 0.0, duration, earliest_start: self.now, experiment: entry.exp, measuring };
        let ticket = self.devices.submit(op);
        self.service.insert(ticket, (node, self.now));
        self.servers.list[node].start(entry, self.now + planned);
        riders.iter().for_each(|&r| self.servers.list[node].ride(r));
        std::iter::once(entry).chain(riders).for_each(|e| self.started(node, e));
    }

    /// `entry` starts at `node` now: the records and the rule hear of it.
    fn started(&mut self, node: NodeId, entry: Entry) {
        self.begun.entry(entry.exp).or_insert(self.now);
        self.note_time_sensitive(&entry);
        self.windows.started(&entry, self.now);
        self.incumbent[node] = Some(entry.exp);
        if entry.attempts > 0 {
            self.record.answered(entry.exp, self.now);
        }
        self.session.on_start(&entry, node, self.now);
    }

    /// The run started at `start` on `node` came back done: it ends now, unless it waits to be
    /// unloaded first (`ops/operators.rs`).
    pub(super) fn done(&mut self, node: NodeId, start: f64, c: Completion) {
        let storage = matches!(&self.servers.list[node].state, ServerState::Busy { entry, .. } if entry.pinned());
        if !storage && self.awaits_unload(node, start, c.idle) {
            return;
        }
        self.finish_run(node, (start, c.idle, c.departure));
    }

    /// The run at `node` ends at `end`, for its entry and its riders.
    pub(super) fn finish_run(&mut self, node: NodeId, (start, idle, end): (f64, f64, f64)) {
        let entry = self.servers.list[node].finish().unwrap_or_else(|| panic!("a completion at node {node}, which serves nothing"));
        let batch: Vec<Entry> = std::iter::once(entry).chain(self.servers.list[node].take_riders()).collect();
        self.servers.touch(node);
        batch.iter().for_each(|&e| self.performed(e, node, (start, idle, end)));
        // Before the plan moves, so nothing is held at (or routed to) an instrument now down.
        self.break_if_pending(node);
        self.hold_finished(node, &batch);
        batch.iter().for_each(|&e| self.advance_plan(e, node, end));
        self.stow_waiting(node, &batch);
    }

    /// `entry` was served at `node` from `start` (the device waited `idle` of it) to `end`.
    fn performed(&mut self, entry: Entry, node: NodeId, (start, idle, end): (f64, f64, f64)) {
        self.session.on_complete(&Served { entry, node, start, end, minutes: end - start, performed: true });
        self.exps.get_mut(entry.exp).served_minutes += end - start;
        self.windows.finished(&entry, end);
        let plates = self.plates_of(&entry);
        let recorded = self.since.recorded(&entry);
        self.record.served(&recorded, &plates, node, (start + idle, end));
        if entry.visit == Visit::Process {
            self.step_performed(entry.exp, entry.step, entry.plates, true);
        }
    }

    /// `entry` is behind its plate (performed or given up on) at `node`, at `t`: the plan moves.
    pub(super) fn advance_plan(&mut self, entry: Entry, node: NodeId, t: f64) {
        let (exp, plate) = (entry.exp, entry.plate.unwrap_or(0));
        let track = self.tracks.get_mut(&exp).expect("an admitted experiment");
        let next = match entry.visit {
            Visit::Retrieve => track.retrieved(plate, t),
            Visit::Process | Visit::Measure => track.completed(entry.step, entry.plate, node, t),
            Visit::Park => return self.unparked(entry.job(), node, t),
            Visit::Return => {
                track.returned(plate);
                Vec::new()
            }
        };
        self.exps.get_mut(exp).refresh(&self.tracks[&exp].work, &self.layout);
        if entry.visit == Visit::Return {
            self.free_slot(exp, plate);
        }
        self.follow(exp, next);
        self.finish_if_done(exp);
    }

    /// What `entry` really takes at `node`: its planned minutes, unless the time is DRAWN at the
    /// visit (`draws_at`): a step whose file states a distribution (its own draw on any instrument,
    /// from `STEP_SEED_SALT`), a step served by an instrument whose own time is a distribution, or
    /// a stage a file left unstated (the instrument's own time). Each draw comes from a stream of
    /// its own per (experiment, step, plate, visit), so it depends on neither the rule nor the
    /// order of service. The queue and the rule keep the planned figure, the draw's mean.
    pub(super) fn served_minutes(&self, entry: &Entry, node: NodeId) -> f64 {
        if !self.draws_at(entry, node) {
            return entry.minutes;
        }
        let key = (u64::from(entry.step) << 20) | (u64::from(entry.plate.unwrap_or(u16::MAX)) << 3) | entry.visit as u64;
        let stream = |salt: u64| StdRng::seed_from_u64(experiment_seed(self.seed, entry.exp) ^ salt ^ key.wrapping_mul(GOLDEN));
        let (plan, graph, params) = (&self.exps.get(entry.exp).plan, self.graph, self.params);
        if let (Visit::Process, Some(m)) = (entry.visit, plan.step_draw(entry.step as usize, &mut stream(STEP_SEED_SALT))) {
            return m;
        }
        let mut rng = stream(SERVE_SEED_SALT);
        match entry.visit {
            Visit::Retrieve => crate::paths::STAGING_TIME + graph.sample_duration(node, params, &mut rng),
            Visit::Return => graph.sample_duration(node, params, &mut rng),
            _ => plan.served_on(entry.step as usize, node, graph, params, &mut rng),
        }
    }

    /// Is `entry`'s time at `node` drawn at the visit rather than planned?
    fn draws_at(&self, entry: &Entry, node: NodeId) -> bool {
        let plan = &self.exps.get(entry.exp).plan;
        let plate = || &plan.plates[entry.plate.unwrap_or(0) as usize];
        let own = self.graph.nodes[node].processing.as_ref().is_some_and(|d| !d.is_constant());
        match entry.visit {
            Visit::Process | Visit::Measure => {
                let step = &plan.steps[entry.step as usize];
                own || step.own_time || step.spread.is_some()
            }
            Visit::Retrieve => plate().own_retrieve,
            Visit::Return => plate().own_return,
            Visit::Park => false,
        }
    }

    /// A time-sensitive step starts now: how long after it became ready, against its `max_wait`.
    fn note_time_sensitive(&mut self, entry: &Entry) {
        if !entry.time_sensitive || entry.pinned() {
            return;
        }
        let max_wait = self.exps.get(entry.exp).plan.steps[entry.step as usize].max_wait.unwrap_or(0.0);
        let ready = self.released.get(&(entry.exp, entry.step)).copied().unwrap_or(self.now);
        self.late.record(self.now - ready, max_wait);
    }

    /// The plates `entry` carries: its one plate, or its step's group.
    pub(super) fn plates_of(&self, entry: &Entry) -> Vec<u16> {
        entry.plate.map_or_else(|| self.exps.get(entry.exp).plan.steps[entry.step as usize].plates.clone(), |p| vec![p])
    }
}
