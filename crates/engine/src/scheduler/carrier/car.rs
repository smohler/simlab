//! car (carrier-aware routing): routing and storage placement for labs with carriers, with ucf as
//! its carrier order and srtf's instrument order and admission.
//!
//! **Routing.** When a step of experiment `j` is ready, its plates standing at `o` (for a group, the
//! places its plates last joined a queue, fetched from the farthest, as the engine does), each
//! candidate instrument `i` is priced:
//!
//! - `g`: the earliest a unit whose kind serves the benches of `o` and `i` can reach `o`: when it
//!   is next free (now; at the end of its trip; when the service at the door where it holds ends;
//!   the next opening of its hours), plus its empty leg. A plate already at `i` needs no unit.
//! - `S`: the later of `g` + the loaded leg and the candidate's planned start (`start_est`: the
//!   rest of its service and its queued and inbound work, in its hours); if a finished plate is
//!   inside `i`, no earlier than a unit can reach `i` to take it out.
//! - The cost `S + p + 30 [only a person can make the move] + 1/2 z`, `p` the step's minutes on
//!   `i` and `z` the minutes from `S + p` until a kind that serves `i`'s bench and the plates'
//!   storage is at work (the wait, after the step, for a unit able to take the plates on).
//!
//! It routes to the least cost, ties to the lowest node id.
//!
//! **Storage placement** (`place.rs`): an experiment's plates are stored on the bench of least
//! planned work per instrument, plus 60 minutes for each step of the experiment whose type (class,
//! and type if it names one) the bench lacks, so that its moves stay within reach of that bench's
//! carriers.
//!
//! The constants 30 ([`PERSON_MINUTES`]), 1/2 ([`WAIT_WEIGHT`]) and 60 (`place::LACK_MINUTES`) are
//! tuned values, not derived. The estimates are planned figures.
//!
//! **Without carriers** a move takes only its transit: `g` is now, no move is a person's, `z` is 0,
//! so car routes each step to the instrument where it would FINISH first (start + its minutes, a
//! finish-time router) and places storage by bench work and types as above; ucf orders nothing.

use super::place;
use super::ucf;
use super::units::{at_work, person_only, reach};
use crate::engine::core::entry::Map;
use crate::engine::core::{Entry, ExpId, ExpView, Job, NodeId, Visit};
use crate::scheduler::{srtf, AdmitCtx, Candidate, CarryCtx, Init, PickCtx, RouteCtx, Scheduler, Session};
use rand::RngCore;

/// Minutes charged to a move only a person can make: people are few and work in shifts.
pub const PERSON_MINUTES: f64 = 30.0;
/// The weight of the wait, after the step, for a unit able to take the plates on.
pub const WAIT_WEIGHT: f64 = 0.5;

/// The rule.
#[derive(Debug, Clone, Copy)]
pub struct Car;

impl Scheduler for Car {
    fn name(&self) -> &'static str {
        "car"
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(Places::default())
    }
}

/// Where each plate last joined a queue, and where it is stored: learnt from the commits.
#[derive(Debug, Default, Clone)]
pub(super) struct Places {
    at: Map<(ExpId, u16), NodeId>,
    home: Map<(ExpId, u16), NodeId>,
}

impl Session for Places {
    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        if ctx.visit == Visit::Retrieve {
            return place::bench(ctx);
        }
        let origins = self.origins(ctx);
        let cost = |c: &Candidate| self.cost(ctx, c, &origins);
        ctx.candidates.iter().map(|c| (c.node, cost(c))).min_by(|a, b| a.1.total_cmp(&b.1)).expect("a step has a candidate").0
    }

    fn pick(&self, ctx: &PickCtx, rng: &mut dyn RngCore) -> usize {
        srtf().pick(ctx, rng)
    }

    fn admit(&self, ctx: &AdmitCtx, rng: &mut dyn RngCore) -> usize {
        srtf().admit(ctx, rng)
    }

    fn carry(&self, ctx: &CarryCtx) -> usize {
        ucf::order(ctx)
    }

    fn on_route(&mut self, job: &Job, to: NodeId, _now: f64) {
        if let (Visit::Retrieve, Some(p)) = (job.visit, job.plate) {
            self.home.insert((job.exp, p), to);
        }
    }

    fn on_enqueue(&mut self, entry: &Entry, at: NodeId, exp: &ExpView) {
        let plates = entry.plate.map_or_else(|| exp.plan.steps[entry.step as usize].plates.clone(), |p| vec![p]);
        for p in plates {
            self.at.insert((entry.exp, p), at);
        }
    }

    fn on_leave(&mut self, exp: ExpId, _now: f64) {
        self.at.retain(|k, _| k.0 != exp);
        self.home.retain(|k, _| k.0 != exp);
    }
}

impl Places {
    /// Where the plates of the routed step stand: each one's last queue, or the context's origin.
    pub(super) fn origins(&self, ctx: &RouteCtx) -> Vec<NodeId> {
        let plates = &ctx.exp.plan.steps[ctx.step as usize].plates;
        let mut v: Vec<NodeId> = if ctx.plates > 1 { plates.iter().filter_map(|&p| self.at.get(&(ctx.exp.id, p)).copied()).collect() } else { Vec::new() };
        v.push(ctx.origin);
        v.sort_unstable();
        v.dedup();
        v
    }

    /// The step's cost on `c` (see the module's documentation).
    pub(super) fn cost(&self, ctx: &RouteCtx, c: &Candidate, origins: &[NodeId]) -> f64 {
        let lab = ctx.lab;
        let moved = origins.iter().any(|&o| o != c.node);
        let nodes: Vec<NodeId> = origins.iter().copied().chain([c.node]).collect();
        let mut start = arrival(ctx, c, origins).max(c.start_est);
        if lab.servers.list[c.node].held > 0 {
            start = start.max(reach(lab, ctx.now, &[c.node], c.node).unwrap_or(ctx.now));
        }
        let end = start + c.minutes;
        let person = if moved && person_only(lab, &nodes) { PERSON_MINUTES } else { 0.0 };
        let on = [c.node, self.home_of(ctx)];
        end + person + WAIT_WEIGHT * at_work(lab, &on, end).map_or(0.0, |t| t - end)
    }

    /// Where the step's first plate is stored; its origin when not known.
    fn home_of(&self, ctx: &RouteCtx) -> NodeId {
        let first = ctx.exp.plan.steps[ctx.step as usize].plates.first().copied().unwrap_or(0);
        self.home.get(&(ctx.exp.id, first)).copied().unwrap_or(ctx.origin)
    }
}

/// When the routed step's plates, standing at `origins`, could be at `c`: `g`, the earliest a unit
/// serving both ends can reach the farthest origin (now when no kind serves them, as without
/// carriers), plus the loaded leg; now when every plate already stands at `c`.
pub(super) fn arrival(ctx: &RouteCtx, c: &Candidate, origins: &[NodeId]) -> f64 {
    let lab = ctx.lab;
    if origins.iter().all(|&o| o == c.node) {
        return ctx.now;
    }
    let nodes: Vec<NodeId> = origins.iter().copied().chain([c.node]).collect();
    let far = *origins.iter().max_by(|a, b| lab.layout.transit(**a, c.node).total_cmp(&lab.layout.transit(**b, c.node))).expect("one origin");
    reach(lab, ctx.now, &nodes, far).unwrap_or(ctx.now).max(ctx.now) + c.transit
}
