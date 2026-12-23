//! The timetable hooks (`Session::timetable`, `wait`, `replans`): a rule that keeps instruments to
//! a plan fixed before the run. Off by default, so every rule that decides as it goes runs as
//! before (the rest of `corelab` and `unchanged` pin that).
//!
//! **Kept work** (worked by hand, the scenario of `failure.rs`): one Store, one Centrifuge, `Inc1`,
//! `Inc2`; five one-step experiments at 0, incubate 100 each; `downtime` 50. fcfs routes E0, E2,
//! E4 to Inc1 and E1, E3 to Inc2; Inc1's second dispatch (E2, at 103) fails. Deciding as it
//! goes, E2 and E4 are routed again to Inc2. Under a timetable both stay at Inc1: down 103-153,
//! then E2 (the failed entry, back at its own place, first in join order) 153-253, then E4
//! 253-353, while Inc2 serves only E1 and E3.
//!
//! **Waiting for the plan** (on `one`: Store, Centrifuge, a single `Inc`; two experiments at 0): E0
//! joins Inc at 3 and E1 at 6. A timetable that serves E1 first keeps Inc idle 3-6 (`wait`),
//! then serves E1 6-106 and E0 106-206; without `wait` fcfs serves E0 3-103.

use super::failure::{five, incubated_at, INC1, INC2};
use super::fleet::Failing;
use super::lab::{assert_sane, chain, one, run_local, run_on, scenario};
use rand::RngCore;
use simlab::engine::core::{Entry, NodeId};
use simlab::paths::Busy;
use simlab::scheduler::{compose, Init, PickCtx, RouteCtx, Scheduler, Session};

/// fcfs that keeps a timetable: work stays with the instrument it was routed to.
#[derive(Clone)]
struct Kept;

impl Scheduler for Kept {
    fn name(&self) -> &'static str {
        "kept"
    }
    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(Kept)
    }
}

impl Session for Kept {
    fn timetable(&self) -> bool {
        true
    }
}

#[test]
fn under_a_timetable_a_failures_work_waits_at_its_instrument_and_starts_first_after_the_repair() {
    let mut busy = Busy::new(4);
    let r = run_on(&Kept, five(), &mut Failing::new(&mut busy, INC1, 2));
    assert_eq!(incubated_at(&r, 2), (INC1, 153.0), "the failed entry starts at its repair, on its own instrument");
    assert_eq!(incubated_at(&r, 4), (INC1, 253.0), "the queue stays, in its order");
    assert_eq!((incubated_at(&r, 1).0, incubated_at(&r, 3).0), (INC2, INC2));
    let inc2: Vec<usize> = (0..5).filter(|&e| incubated_at(&r, e).0 == INC2).collect();
    assert_eq!(inc2, vec![1, 3], "nothing moved to the instrument that stayed up");
    assert_sane(&r);
}

/// Serves `first` before anyone else at the instrument named `at`, idle until it is there.
struct First {
    at: &'static str,
    first: usize,
}

#[derive(Clone)]
struct FirstRun {
    node: NodeId,
    first: usize,
    started: bool,
}

impl Scheduler for First {
    fn name(&self) -> &'static str {
        "first"
    }
    fn session(&self, init: &Init) -> Box<dyn Session> {
        let node = init.graph.nodes.iter().position(|n| n.name.as_deref() == Some(self.at)).expect("the lab has it");
        Box::new(FirstRun { node, first: self.first, started: false })
    }
}

impl Session for FirstRun {
    fn timetable(&self) -> bool {
        true
    }
    fn wait(&self, ctx: &PickCtx) -> bool {
        ctx.node == self.node && !self.started && !ctx.waiting.iter().any(|e| e.exp == self.first)
    }
    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        ctx.waiting.iter().position(|e| e.exp == self.first && ctx.node == self.node).unwrap_or(0)
    }
    fn on_start(&mut self, entry: &Entry, at: NodeId, _now: f64) {
        self.started |= at == self.node && entry.exp == self.first;
    }
}

#[test]
fn a_timetable_keeps_an_instrument_idle_until_the_entry_it_serves_next_is_there() {
    let day = || scenario(&one(), (0..2).map(|_| chain(0.0, &[("Single/Long", 100.0)], None)).collect());
    let inc = day().0.nodes.iter().position(|n| n.name.as_deref() == Some("Inc")).expect("the lab has Inc");
    let r = run_local(&First { at: "Inc", first: 1 }, day());
    assert_eq!((incubated_at(&r, 1), incubated_at(&r, 0)), ((inc, 6.0), (inc, 106.0)));
    assert_sane(&r);
}

/// What a replanning timetable was told, in order: `(hook, experiment, nodes)`.
type Told = std::sync::Arc<std::sync::Mutex<Vec<(&'static str, usize, Vec<NodeId>)>>>;

/// A timetable revised at each failure (`replans`), writing down what it is told.
#[derive(Clone, Default)]
struct Replanned(Told);

impl Scheduler for Replanned {
    fn name(&self) -> &'static str {
        "replanned"
    }
    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(self.clone())
    }
}

impl Session for Replanned {
    fn timetable(&self) -> bool {
        true
    }
    fn replans(&self) -> bool {
        true
    }
    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        self.0.lock().unwrap().push(("route", ctx.exp.id, ctx.candidates.iter().map(|c| c.node).collect()));
        compose::earliest_start(ctx)
    }
    fn on_withdraw(&mut self, entry: &Entry, at: NodeId, _now: f64) {
        self.0.lock().unwrap().push(("withdraw", entry.exp, vec![at]));
    }
}

/// Under `replans` the failed entry E2 and E4, waiting behind it, are each withdrawn and then
/// routed again, with the down Inc1 offered beside Inc2 (a plan may wait for a repair).
#[test]
fn a_replanning_timetable_is_told_of_each_withdrawal_before_routing_it_again() {
    let rule = Replanned::default();
    let mut busy = Busy::new(4);
    run_on(&rule, five(), &mut Failing::new(&mut busy, INC1, 2));
    let log = rule.0.lock().unwrap();
    for e in [2, 4] {
        let told = log.iter().position(|x| *x == ("withdraw", e, vec![INC1])).unwrap_or_else(|| panic!("E{e} was not withdrawn"));
        let again = log[told..].iter().find(|x| x.0 == "route" && x.1 == e).unwrap_or_else(|| panic!("E{e} was not routed again"));
        assert_eq!(again.2, vec![INC1, INC2], "E{e}: the down instrument is offered too");
    }
}
