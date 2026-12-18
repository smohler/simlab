//! What each `Session` hook is handed (ENGINE_PLAN 2.2): the routing candidates, the pick,
//! admission and hold contexts, built by `engine::core` from its live state.

use crate::engine::core::{Entry, ExpId, ExpView, Experiments, LabState, NodeId, Visit};
use crate::graph::NodeTraits;

// The contexts (ENGINE_PLAN 2.2): what each `Session` hook is handed. Built by `engine::core`
// from its live state.

/// One UP instrument of the routed class, as it stands now (`Server::candidate`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    pub node: NodeId,
    pub bench: usize,
    /// From the plate's origin.
    pub transit: f64,
    /// This step on this instrument.
    pub minutes: f64,
    /// Minutes left of what is in service (or of a repair).
    pub residual: f64,
    /// The minutes, jobs and plates waiting for this instrument: queued there, plus routed there
    /// and still travelling (rebuild slice 5b). `jobs` and `plates` count the one in service too.
    pub queued_minutes: f64,
    pub jobs: u32,
    pub plates: u32,
    /// `max(now + transit, now + residual + queued_minutes)`, in the lab's hours ([`Candidate::within`]).
    pub start_est: f64,
    /// `start_est + minutes`.
    pub finish_est: f64,
}

impl Candidate {
    /// The same candidate in a lab with closing hours: its queue is worked from when the lab is
    /// next open after what is in service, and the step starts in open hours. A queue long enough
    /// to run into a LATER closing is not stretched over it. Round the clock it changes nothing.
    pub fn within(self, hours: &crate::parameters::Hours, now: f64) -> Self {
        let free = hours.next_open(now + self.residual) + self.queued_minutes;
        let start_est = hours.next_open((now + self.transit).max(free));
        Self { start_est, finish_est: start_est + self.minutes, ..self }
    }
}

/// A step is ready: which instrument takes it. `candidates` are in node-id order.
pub struct RouteCtx<'a> {
    pub now: f64,
    pub exp: &'a ExpView,
    pub step: u16,
    pub visit: Visit,
    /// The plate a single-plate job carries; `None` for a multi-plate step's group. With
    /// `(exp.id, step, visit)` it names the job, so a plan keyed by plate can route it.
    pub plate: Option<u16>,
    pub plates: u16,
    pub origin: NodeId,
    pub time_sensitive: bool,
    pub next_class: Option<NodeTraits>,
    pub candidates: &'a [Candidate],
    pub lab: &'a LabState<'a>,
    /// Every experiment of the run, for a router that weighs what waits at each candidate.
    pub exps: &'a Experiments,
}

impl RouteCtx<'_> {
    /// The instrument type the routed step names, if any.
    pub fn wanted(&self) -> Option<&str> {
        self.exp.plan.steps.get(self.step as usize)?.instrument_type.as_deref()
    }
}

/// An instrument freed: whom it serves. `waiting` is its queue, in join order; the answer is an
/// index into it. `incumbent` is the experiment it served last.
pub struct PickCtx<'a> {
    pub now: f64,
    pub node: NodeId,
    pub incumbent: Option<ExpId>,
    pub waiting: &'a [Entry],
    pub exps: &'a Experiments,
    pub lab: &'a LabState<'a>,
}

/// The gate asks who enters storage next: an index into `backlog` (arrival order).
pub struct AdmitCtx<'a> {
    pub now: f64,
    pub backlog: &'a [ExpId],
    pub free_slots: usize,
    pub exps: &'a Experiments,
}

/// A plate finished a step at `node` and its next step can be served there: keep it in place?
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoldCtx {
    pub now: f64,
    pub node: NodeId,
    pub next_time_sensitive: bool,
    pub others_waiting: u32,
}

/// A move between two places, as a rule sees it (only on a lab with `[[carrier]]`): `plates` of
/// `exp` (the one plate `plate`, or a multi-plate step's group) leave `from` (for a group picked
/// up in several places, the farthest of them) for `to`, `loaded` minutes away, where they take
/// `minutes` (the step, or the storage robot's minutes). `asked` is when the move asked for a
/// carrier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveView {
    pub exp: ExpId,
    pub step: u16,
    pub visit: Visit,
    pub plate: Option<u16>,
    pub plates: u16,
    pub from: NodeId,
    pub to: NodeId,
    pub loaded: f64,
    pub minutes: f64,
    pub asked: f64,
}

/// One carrier unit now (`LabState::carriers`). `pool` indexes the lab's carrier kinds
/// (`Graph::lab`'s `carriers`, with their benches and hours). `at` is where it stands, or, while
/// it travels, where its trip ends, at `arrives`. A unit that is not `free` travels or HOLDS
/// plates at `at`'s door (no room there yet); `load` is the move it carries, `None` when free.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarrierView {
    pub pool: usize,
    pub at: NodeId,
    pub free: bool,
    pub holding: bool,
    pub arrives: Option<f64>,
    pub load: Option<MoveView>,
}

/// Free carriers can take more than one waiting move (only on a lab with `[[carrier]]`): which
/// goes first? `moves` are those a free unit on shift can take now, oldest first; the answer is
/// an index into it. The free unit nearest the chosen move's pickup takes it (`free_unit`), and
/// the rule is asked again while two or more remain takeable.
pub struct CarryCtx<'a> {
    pub now: f64,
    pub moves: &'a [MoveView],
    pub exps: &'a Experiments,
    pub lab: &'a LabState<'a>,
}
