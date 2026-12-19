//! The day a run is given, as a `planning::Problem` ([`day_problem`]): the operations every
//! timetable of it places, read off each experiment's plan exactly as the engine carries it out.
//!
//! - **Operations.** Per plate, its retrieval (any storage node of its zone, its retrieval
//!   minutes) and, unless its plan discards it, its return (its retrieval's node, its return
//!   minutes). Per step that names a plate, one operation per plate on a single-plate class and
//!   one for the group on a multi-plate class (`progress.rs`, `hold.rs`), keyed `Measure` for the
//!   measurement step, eligible on each instrument of its class, type and zone
//!   (`routing.rs`'s candidates) for `Plan::minutes_on` there.
//! - **Release.** A retrieval not before its experiment's submission; a step not before its
//!   declared release. A derived experiment arrives when its parent step is whole, so its
//!   retrievals follow every operation of that step instead.
//! - **Precedence**, as `progress.rs` releases a step: after the operation just before it in the
//!   chain of each of its plates (with the transit, for the plates the operation carries; without,
//!   for the step's other plates: the sync), and after every operation of each step it depends on.
//!   A return follows its plate's last operation, with the transit home.
//!
//! What only delays (staffed hours, operators, preparation, carriers) is not a constraint here.

use crate::demand::DemandEvent;
use crate::engine::core::Setup;
use crate::graph::{Graph, NodeCapacity, STORAGE_TRAITS};
use crate::parameters::Parameters;
use crate::paths::plan::Plan;
use crate::planning::{After, Key, Op, Problem, Status, Visit};
use std::collections::HashMap;

/// The day of `events` on `graph` as a problem posed at minute 0. `seed` is the run's: on a lab
/// that declares types, it is what names each generated step's type (`Setup::new`).
pub fn day_problem(graph: &Graph, params: &Parameters, events: &[DemandEvent], seed: u64) -> Problem {
    let setup = Setup::new(graph, params, events, seed);
    let benches = graph.nodes.iter().map(|n| n.bench).collect();
    let problem = Problem { now: 0.0, benches, within: params.i2i_time, between: params.b2b_time, ops: Vec::new(), down: Default::default() };
    let mut b = Builder { graph, params, problem, steps: HashMap::new(), retrieves: HashMap::new() };
    events.iter().zip(&setup.plans).for_each(|(e, plan)| b.experiment(e, plan));
    events.iter().for_each(|e| b.derived(e));
    b.problem
}

/// The problem as it is built, and where each experiment's operations are.
struct Builder<'a> {
    graph: &'a Graph,
    params: &'a Parameters,
    problem: Problem,
    /// Each (experiment, step)'s operations, and each experiment's retrievals by plate.
    steps: HashMap<(usize, u16), Vec<usize>>,
    retrieves: HashMap<usize, Vec<usize>>,
}

/// One experiment as it is built: its id, zone and plan, and each plate's latest operation.
struct Exp<'p> {
    id: usize,
    zone: Option<&'p str>,
    plan: &'p Plan,
    last: Vec<usize>,
}

impl Builder<'_> {
    fn experiment(&mut self, e: &DemandEvent, plan: &Plan) {
        let zone = e.dag.as_ref().and_then(|d| d.zone.as_deref());
        let submitted = if derived(e) { 0.0 } else { e.time };
        let mut x = Exp { id: e.experiment_id, zone, plan, last: Vec::new() };
        x.last = (0..plan.plates.len() as u16).map(|p| self.retrieve(&x, p, submitted)).collect();
        self.retrieves.insert(x.id, x.last.clone());
        for i in (0..plan.steps.len()).filter(|&i| !plan.steps[i].plates.is_empty()) {
            let release = plan.steps[i].window.release(e.time).filter(|_| !derived(e)).unwrap_or(0.0);
            self.step(&mut x, i, release);
        }
        let kept = (0..plan.plates.len() as u16).filter(|&p| plan.plates[p as usize].trash_after.is_none());
        kept.collect::<Vec<_>>().into_iter().for_each(|p| self.give_back(&x, p));
    }

    fn push(&mut self, key: Key, on: Vec<(usize, f64)>, release: f64, after: Vec<After>, home: Option<usize>) -> usize {
        self.problem.ops.push(Op { key, on, release, after, home, status: Status::Open });
        self.problem.ops.len() - 1
    }

    /// The storage nodes `x` may keep a plate in, each taking `minutes`.
    fn storage(&self, x: &Exp, minutes: f64) -> Vec<(usize, f64)> {
        let may = |n: &&crate::graph::Node| n.traits == STORAGE_TRAITS && n.ops.admits(x.zone);
        self.graph.nodes.iter().filter(may).map(|n| (n.id, minutes)).collect()
    }

    fn retrieve(&mut self, x: &Exp, plate: u16, submitted: f64) -> usize {
        let key = Key { exp: x.id, step: 0, visit: Visit::Retrieve, plate: Some(plate) };
        let on = self.storage(x, x.plan.plates[plate as usize].retrieve_min);
        self.push(key, on, submitted, Vec::new(), None)
    }

    fn give_back(&mut self, x: &Exp, plate: u16) {
        let key = Key { exp: x.id, step: x.plan.steps.len().saturating_sub(1) as u16, visit: Visit::Return, plate: Some(plate) };
        let on = self.storage(x, x.plan.plates[plate as usize].return_min);
        let after = vec![After { op: x.last[plate as usize], travel: true }];
        self.push(key, on, 0.0, after, Some(self.retrieves[&x.id][plate as usize]));
    }

    /// Step `i` of `x`: its operations, each after what releases the step.
    fn step(&mut self, x: &mut Exp, i: usize, release: f64) {
        let (plan, on) = (x.plan, self.eligible(x, i));
        let s = &plan.steps[i];
        let visit = if i + 1 == plan.steps.len() && plan.plates.iter().any(|p| p.measured) { Visit::Measure } else { Visit::Process };
        let groups: Vec<Option<u16>> = if s.class.capacity == NodeCapacity::MultiSample { vec![None] } else { s.plates.iter().map(|&p| Some(p)).collect() };
        let mut ops = Vec::with_capacity(groups.len());
        for g in groups {
            let (key, after) = (Key { exp: x.id, step: i as u16, visit, plate: g }, self.preds(x, i, g));
            ops.push(self.push(key, on.clone(), release, after, None));
        }
        // One operation per plate, in the step's plate order, or one for them all.
        s.plates.iter().enumerate().for_each(|(k, &p)| x.last[p as usize] = ops[k.min(ops.len() - 1)]);
        self.steps.insert((x.id, i as u16), ops);
    }

    /// The instruments that may serve step `i` of `x`, with its minutes on each.
    fn eligible(&self, x: &Exp, i: usize) -> Vec<(usize, f64)> {
        let s = &x.plan.steps[i];
        let may = |n: &&crate::graph::Node| n.traits == s.class && n.serves(s.instrument_type.as_deref()) && n.ops.admits(x.zone);
        self.graph.nodes.iter().filter(may).map(|n| (n.id, x.plan.minutes_on(i, n.id, self.graph, self.params))).collect()
    }

    /// What the operation of step `i` carrying `group` (`None`: all its plates) follows.
    fn preds(&self, x: &Exp, i: usize, group: Option<u16>) -> Vec<After> {
        let s = &x.plan.steps[i];
        let mut after: Vec<After> = Vec::new();
        for &p in &s.plates {
            add(&mut after, x.last[p as usize], group.is_none_or(|g| g == p));
        }
        for d in &s.deps {
            self.steps.get(&(x.id, *d)).into_iter().flatten().for_each(|&op| add(&mut after, op, false));
        }
        after
    }

    /// A derived experiment's retrievals follow every operation of the step that releases it.
    fn derived(&mut self, e: &DemandEvent) {
        let Some(s) = e.dag.as_ref().and_then(|d| d.spawned) else { return };
        let parent = self.steps.get(&(s.parent, s.step)).cloned().unwrap_or_default();
        for r in self.retrieves.get(&e.experiment_id).cloned().unwrap_or_default() {
            parent.iter().for_each(|&op| add(&mut self.problem.ops[r].after, op, false));
        }
    }
}

/// Is `e` released by another experiment's step rather than submitted?
pub(super) fn derived(e: &DemandEvent) -> bool {
    e.dag.as_ref().is_some_and(|d| d.spawned.is_some())
}

/// `op` precedes, with the transit when `travel`; listed once, travelling if either says so.
fn add(after: &mut Vec<After>, op: usize, travel: bool) {
    match after.iter_mut().find(|a| a.op == op) {
        Some(a) => a.travel |= travel,
        None => after.push(After { op, travel }),
    }
}
