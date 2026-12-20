//! RE-PLANNING at a failure (issue #81): a rule that `replans` is handed a snapshot of its run
//! ([`Core::replan`], at a `Kind::Replan`), and reads from it the rest of the day as a
//! `planning::Problem` ([`Snapshot::problem`]).
//!
//! The problem is the day's (`scheduler::day_problem`) with the run's state at the instant:
//! - **fixed**: every entry served (`Record`), and every one in service, until its end;
//! - **bound**: every entry queued, travelling to a queue (a join or a carrier's delivery still
//!   due) or parked on its way back to an instrument, to that instrument;
//! - **at**: work queued at or on its way to a DOWN instrument (other than storage visits, which
//!   wait for their own node): it is routed again when it arrives while another instrument that
//!   may serve it is up (`routing.rs`, the work a failure just moved), and offered again at the
//!   first repair in its class otherwise (`failure.rs`), so it is free to place, from there;
//! - **down**: each instrument down, until its repair.
//!
//! Entries a park makes are not in the problem (they are the engine's), nor are they here.
//!
//! An insertion repair also reads which instruments went down at the instant
//! ([`Snapshot::went_down`]) and the run as a rule reads it ([`Snapshot::read`]), to weigh each
//! experiment as the priced rules do.

use super::super::entry::{Entry, Job, NodeId};
use super::super::events::Kind;
use super::super::servers::ServerState;
use super::super::state::{Core, Ground};
use super::super::views::{Experiments, LabState};
use super::Snapshot;
use crate::parameters::Parameters;
use crate::planning::{Key, Problem, Status};
use crate::scheduler::planned::key_of;
use std::collections::HashMap;

impl Core<'_> {
    /// A `Kind::Replan`: the rule is handed the run as it stands, when the run can be copied
    /// (only an in-process one can). A rule that needs the copy says so when it has none, rather
    /// than carry on as a rule that does not re-plan.
    pub(in super::super) fn replan(&mut self) {
        let ground = Ground { graph: self.graph, params: self.params, events: self.week };
        let snapshot = self.snapshot(ground, "replan");
        self.session.on_replan(snapshot.as_ref());
        self.wake_plan();
    }
}

impl<'a> Snapshot<'a> {
    /// The parameters the run was under.
    pub fn params(&self) -> &'a Parameters {
        self.core.params
    }

    /// The rest of the day from the instant, as a problem: see the module header.
    pub fn problem(&self) -> Problem {
        let c = &self.core;
        let mut rest = Rest { index: HashMap::new(), problem: crate::scheduler::day_problem(c.graph, c.params, c.week, c.seed) };
        (rest.index, rest.problem.now) = (rest.problem.index(), c.now);
        c.record.served_so_far().iter().for_each(|(k, &(n, s, e))| rest.set(*k, Status::Fixed { node: n, start: s, end: e }));
        (0..c.servers.list.len()).for_each(|n| c.servers_state(n, &mut rest));
        c.events.kinds().for_each(|k| c.travelling(k, &mut rest));
        c.parked.values().for_each(|p| rest.set(job_key(&p.job), c.held(p.job, p.node)));
        rest.problem
    }

    /// The instruments that went down at the instant (a failure of a service there, or a
    /// breakdown), by node id.
    pub fn went_down(&self) -> Vec<NodeId> {
        let c = &self.core;
        let broke = c.breakdowns.list.iter().filter(|b| b.start == c.now).map(|b| b.node);
        let mut nodes: Vec<NodeId> = c.record.failed_at(c.now).chain(broke).collect();
        nodes.sort_unstable();
        nodes.dedup();
        nodes
    }

    /// `read` the run at the instant as a rule reads it: the lab's state and the experiments.
    pub fn read<R>(&self, read: impl FnOnce(&LabState, &Experiments) -> R) -> R {
        let c = &self.core;
        let carriers = c.carrier_views();
        let lab = LabState { graph: c.graph, servers: &c.servers, layout: &c.layout, carriers: &carriers };
        read(&lab, &c.exps)
    }
}

/// The problem as the state is written into it, and where each operation is.
struct Rest {
    index: HashMap<Key, usize>,
    problem: Problem,
}

impl Rest {
    /// `key`'s operation stands so; an entry the problem does not have (a park) is passed over.
    fn set(&mut self, key: Key, status: Status) {
        if let Some(&i) = self.index.get(&key) {
            self.problem.ops[i].status = status;
        }
    }
}

fn job_key(job: &Job) -> Key {
    Key { exp: job.exp, step: job.step, visit: job.visit, plate: job.plate }
}

impl Core<'_> {
    /// Node `n`: down until its repair, or what it serves (fixed until its end), and its queue.
    fn servers_state(&self, n: NodeId, rest: &mut Rest) {
        let server = &self.servers.list[n];
        match &server.state {
            ServerState::Down { until } => _ = rest.problem.down.insert(n, *until),
            ServerState::Busy { entry, until } => {
                let start = self.service.values().filter(|s| s.0 == n).map(|s| s.1).fold(self.now, f64::min);
                let serving = std::iter::once(entry).chain(&server.riders);
                serving.for_each(|e: &Entry| rest.set(key_of(e), Status::Fixed { node: n, start, end: *until }));
            }
            ServerState::Idle => {}
        }
        server.queue.iter().for_each(|e| rest.set(key_of(e), self.held(e.job(), n)));
    }

    /// Work queued at or bound for `node`: bound there, unless `node` is down and it may go on.
    fn held(&self, job: Job, node: NodeId) -> Status {
        if self.servers.list[node].is_down() && !job.visit.pinned() { Status::At(node) } else { Status::Bound(node) }
    }

    /// A pending event that carries a job to an instrument.
    fn travelling(&self, kind: &Kind, rest: &mut Rest) {
        let (Kind::Join { job, node, .. } | Kind::Deliver { job, node, .. }) = kind else { return };
        rest.set(job_key(job), self.held(*job, *node));
    }
}
