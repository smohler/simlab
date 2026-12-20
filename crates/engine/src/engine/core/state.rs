//! One run's live state (rebuild slice 5a2): what the loop (`port`), routing, dispatch, failures
//! and the record all read and change. Every field is the core's own; a rule sees it only through
//! the contexts `scheduler::context` defines, built from shared references to these.
//!
//! [`Setup`] is what a run is given: the facility, its parameters, the week, the seed and each
//! event's [`Plan`] (read off the DAG it carries, or handed in directly by a test).

use super::entry::{Entry, EntryIds, ExpId, Job, Map, NodeId, Visit};
use super::events::Events;
use super::gate::{Gate, Slots};
use super::progress::Track;
use super::record::Record;
use super::servers::Servers;
use super::views::{self, ExpView, Experiments, Layout};
use crate::demand::DemandEvent;
use crate::engine::TimeSensitive;
use crate::graph::{Graph, STORAGE_TRAITS};
use crate::parameters::Parameters;
use crate::paths::plan::{measured, typed, Plan};
use crate::scheduler::rng::sched_rng;
use crate::scheduler::{Init, Scheduler, Session};
use crate::transport::{Clock, Devices, Ticket};
use rand::rngs::StdRng;
use std::sync::Arc;

/// What one run is given. `plans[i]` is `events[i]`'s plan.
pub struct Setup<'a> {
    pub graph: &'a Graph,
    pub params: &'a Parameters,
    pub events: &'a [DemandEvent],
    pub seed: u64,
    pub plans: Vec<Arc<Plan>>,
}

impl<'a> Setup<'a> {
    /// Each event's plan read off the DAG it carries. Panics on an event without one: every
    /// front end attaches one (`DemandEvent::dag`), so a bare event is a caller's bug.
    ///
    /// On a lab that declares types, each generated step first takes a type of its class
    /// (`paths::plan::typed`, #60), from its experiment's salted type stream, and on a lab that
    /// names its measuring types its measurement takes one of them (`paths::plan::measured`,
    /// #122), from its own salted stream.
    pub fn new(graph: &'a Graph, params: &'a Parameters, events: &'a [DemandEvent], seed: u64) -> Self {
        let typed = typed::has_types(graph);
        let plan = |e: &DemandEvent| {
            let dag = e.dag.as_deref().unwrap_or_else(|| panic!("experiment {} carries no plan", e.experiment_id));
            let stream = crate::engine::helpers::experiment_seed(seed, e.experiment_id);
            let named = if typed { typed::name_types(dag, graph, stream ^ typed::TYPE_SEED_SALT) } else { None };
            let named = named.as_ref().unwrap_or(dag);
            let measured = measured::name_measurement(named, graph, params, stream ^ measured::MEASURE_SEED_SALT);
            Arc::new(Plan::from_dag(measured.as_ref().unwrap_or(named), graph, params))
        };
        Self { graph, params, events, seed, plans: events.iter().map(plan).collect() }
    }

    pub(super) fn ground(&self) -> Ground<'a> {
        Ground { graph: self.graph, params: self.params, events: self.events }
    }
}

/// What a run borrows for its whole length: the facility, its parameters and the week. A
/// snapshot's continuation is given its own (`snapshot`), its parameters possibly not the run's.
#[derive(Clone, Copy)]
pub(super) struct Ground<'a> {
    pub graph: &'a Graph,
    pub params: &'a Parameters,
    pub events: &'a [DemandEvent],
}

/// A plate (or a group) passing back through storage between two steps on one instrument (Q3):
/// the job to send back to `node` once its `left` parks are done, and the latest of their
/// arrivals back there so far.
#[derive(Debug, Clone, Copy)]
pub(super) struct Parked {
    pub job: Job,
    pub node: NodeId,
    pub left: usize,
    pub latest: f64,
}

/// The run. Fields are the core's; `pub(super)` so each part of the core reads them directly.
pub(super) struct Core<'a> {
    pub graph: &'a Graph,
    pub params: &'a Parameters,
    pub seed: u64,
    /// The week, in its own order (what a snapshot's continuation reports on, `snapshot`).
    pub week: &'a [DemandEvent],
    pub demand: Map<ExpId, &'a DemandEvent>,
    pub layout: Layout,
    pub servers: Servers,
    pub events: Events,
    pub gate: Gate,
    pub slots: Slots,
    pub exps: Experiments,
    pub tracks: Map<ExpId, Track>,
    pub homes: Map<ExpId, Vec<Option<NodeId>>>,
    pub parked: Map<(ExpId, u16, Option<u16>), Parked>,
    pub record: Record,
    pub ids: EntryIds,
    pub session: Box<dyn Session>,
    pub rng: StdRng,
    pub fail_rngs: Map<ExpId, StdRng>,
    pub devices: &'a mut dyn Devices,
    pub clock: &'a mut dyn Clock,
    pub now: f64,
    /// Each operation on the port: the instrument serving it and when it started.
    pub service: Map<Ticket, (NodeId, f64)>,
    /// The experiment each instrument served last.
    pub incumbent: Vec<Option<ExpId>>,
    /// When each experiment's first visit started: one under way runs on after hours on the
    /// lab's automation, where a new one waits for people (`ops/hours.rs`).
    pub begun: Map<ExpId, f64>,
    /// Arrivals not yet applied.
    pub to_arrive: usize,
    /// When each released time-sensitive step (`max_wait`) became ready, by (experiment, step).
    pub released: Map<(ExpId, u16), f64>,
    /// The time-sensitive steps' record (`Results.time_sensitive`).
    pub late: TimeSensitive,
    /// Plate-visits given up on (`Results.abandoned`).
    pub abandoned: usize,
    /// When a job moved by a failure (or a repair's re-offer) first joined a queue for its
    /// visit, so the wait it had already done is recorded as waiting, not lost into transit.
    pub since: Since,
    /// The instant of the timer event last pushed for the session, so a policy swapped in at a
    /// barrier gets its own timer armed without the same instant being pushed twice.
    pub armed: f64,
    /// Each instrument's opening already in the heap (`Kind::Open`), so one is pushed per wait.
    pub opening: Vec<f64>,
    /// Steps' places in time: plates waiting in storage for a release (`window`).
    pub windows: super::window::Windows,
    /// Instruments breaking down by the clock (`ops/breakdown.rs`).
    pub breakdowns: super::ops::breakdown::Breakdowns,
    /// Each instrument's preparation (`ops/setup.rs`).
    pub preparations: super::ops::setup::Preparations,
    /// The operators on shift (`ops/operators.rs`).
    pub shift: super::ops::operators::Shift,
    /// Work other steps release (`derived.rs`).
    pub derived: super::derived::Derived,
    /// Each batch instrument's runs and entries (`ops/batch.rs`).
    pub fills: super::ops::batch::Fills,
    /// Each zone's copies and the experiments placed in them (`cells`).
    pub cells: super::cells::Cells,
    /// The carriers (`carry`); off without `[[carrier]]`.
    pub carry: super::carry::Carry,
}

impl<'a> Core<'a> {
    pub fn new(setup: &'a Setup<'a>, rule: &dyn Scheduler, devices: &'a mut dyn Devices, clock: &'a mut dyn Clock) -> Self {
        let (graph, params) = (setup.graph, setup.params);
        let mut layout = Layout::new(graph);
        layout.hours = params.hours();
        let storage = layout.class(STORAGE_TRAITS).to_vec();
        let init = Init { seed: setup.seed, graph, params, events: setup.events, now: 0.0 };
        Self {
            graph, params, seed: setup.seed, week: setup.events, demand: demand(setup.events),
            exps: experiments(setup, &layout), servers: Servers::new(graph.nodes.len()), events: Events::default(),
            gate: Gate::default(), slots: slots(graph, storage, params.storage_capacity), tracks: Map::default(),
            homes: Map::default(), parked: Map::default(), record: Record::default(), ids: EntryIds::default(),
            session: rule.session(&init), rng: sched_rng(setup.seed), fail_rngs: Map::default(), devices, clock,
            now: 0.0, service: Map::default(), incumbent: vec![None; graph.nodes.len()], begun: Map::default(), to_arrive: setup.events.len(), layout,
            released: Map::default(), late: TimeSensitive::default(), abandoned: 0, since: Since::default(), armed: f64::NEG_INFINITY, opening: vec![f64::NEG_INFINITY; graph.nodes.len()],
            windows: Default::default(), breakdowns: Default::default(), preparations: Default::default(),
            shift: super::ops::operators::Shift::of(graph.lab.as_ref().and_then(|l| l.operators)),
            derived: super::derived::Derived::of(setup.events), fills: Default::default(), cells: super::cells::Cells::of(graph),
            carry: super::carry::Carry::of(graph),
        }
    }

    /// Where plate `plate` of `exp` keeps its slot. Panics before it has one.
    pub fn home(&self, exp: ExpId, plate: u16) -> NodeId {
        self.homes[&exp][plate as usize].unwrap_or_else(|| panic!("plate {plate} of experiment {exp} has no slot yet"))
    }

    /// Anything left to do: arrivals to apply, experiments waiting or in the system, or an
    /// operation still on the port.
    pub fn work_left(&self) -> bool {
        self.to_arrive > 0 || !self.gate.backlog().is_empty() || self.gate.in_system() > 0 || !self.service.is_empty()
    }
}

/// When a job first queued for a visit, by (experiment, step, plate, visit), for the jobs a failure
/// (or a repair's re-offer) moved: the wait already done is recorded as waiting, not lost into
/// transit. Its own type so the run's state stays cohesive.
#[derive(Clone, Default)]
pub(super) struct Since(Map<(ExpId, u16, Option<u16>, Visit), f64>);

impl Since {
    /// `entry` leaves its queue unserved, to be routed again: the first time it queued for this
    /// visit is kept.
    pub fn moved(&mut self, entry: &Entry) {
        let key = (entry.exp, entry.step, entry.plate, entry.visit);
        let first = self.0.get(&key).map_or(entry.ready, |&t| t.min(entry.ready));
        self.0.insert(key, first);
    }

    /// `entry` as its visit is recorded: arrived when it FIRST queued for this visit.
    pub fn recorded(&mut self, entry: &Entry) -> Entry {
        let key = (entry.exp, entry.step, entry.plate, entry.visit);
        self.0.remove(&key).map_or(*entry, |ready| Entry { ready, ..*entry })
    }
}

/// Each experiment of the week, by id.
pub(super) fn demand(events: &[DemandEvent]) -> Map<ExpId, &DemandEvent> {
    events.iter().map(|e| (e.experiment_id, e)).collect()
}

/// Every event's live view, with its plan and its task.
fn experiments(setup: &Setup, layout: &Layout) -> Experiments {
    let tasks = views::tasks(setup.events);
    let view = |((e, plan), task): ((&DemandEvent, &Arc<Plan>), &Option<views::Task>)| ExpView::new(e, Arc::clone(plan), *task, layout);
    Experiments::new(setup.events.iter().zip(&setup.plans).zip(&tasks).map(view).collect())
}

/// Each storage node's slots: its own `holds` (issue #37), else the run's `storage_capacity`.
fn slots(graph: &Graph, storage: Vec<usize>, each: usize) -> Slots {
    let cap = storage.iter().map(|&n| graph.nodes[n].ops.holds.unwrap_or(each)).collect();
    Slots::sized(storage, cap)
}
