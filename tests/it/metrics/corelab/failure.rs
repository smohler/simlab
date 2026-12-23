//! Failures and refusals through the core: the failed instrument's work is drained back through
//! the rule's ROUTING from that instrument, the instrument is down for `downtime`, and a refused
//! pick leaves no trace in the rule (a drawn failure never reaches `on_start`).
//!
//! **Scenario** (worked by hand): one Store, one Centrifuge, two incubators `Inc1`, `Inc2`; five
//! one-step experiments at 0, incubate 100 each; `downtime` 50. Retrievals run 0-3, 3-6, ...,
//! 12-15. fcfs routes to the earliest start, ties to the lowest id: E0 at 3 to Inc1 (until 103),
//! E1 at 6 to Inc2 (until 106), E2 at 9 to Inc1 (start 103), E3 at 12 to Inc2 (start 106), E4 at
//! 15 to Inc1 (start 203). At 103 Inc1 frees, and its second dispatch, E2, fails: Inc1 is down
//! 103-153 and E2 (the pick) and E4 (waiting) are routed again from Inc1, where only Inc2 is up.

use super::fleet::{Failing, Fleet};
use super::lab::{chain, lab, run_on, scenario, Ran, CENTRIFUGE, STORE};
use simlab::engine::core::NodeId;
use simlab::paths::Busy;
use simlab::scheduler::{compose, Init, RouteCtx, Scheduler, Served, Session};
use simlab::engine::core::{Entry, ExpView, Job, Visit};
use rand::RngCore;
use std::sync::{Arc, Mutex};

/// What the rule was asked and told: each route's (experiment, origin, candidates), each start's
/// (experiment, node, when), each completion.
#[derive(Default)]
struct Log {
    routes: Vec<(usize, NodeId, Vec<NodeId>)>,
    starts: Vec<(usize, NodeId, f64)>,
    served: Vec<Served>,
    withdrawn: Vec<(usize, NodeId, f64)>,
    routed: Vec<(usize, Visit, NodeId, f64)>,
    joined: Vec<(usize, Visit, NodeId)>,
}

/// fcfs that writes down what it sees.
#[derive(Clone, Default)]
struct Spy(Arc<Mutex<Log>>);

impl Scheduler for Spy {
    fn name(&self) -> &'static str {
        "spy"
    }
    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(self.clone())
    }
}

impl Session for Spy {
    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        let cands = ctx.candidates.iter().map(|c| c.node).collect();
        self.0.lock().unwrap().routes.push((ctx.exp.id, ctx.origin, cands));
        compose::earliest_start(ctx)
    }
    fn on_start(&mut self, entry: &Entry, at: NodeId, now: f64) {
        self.0.lock().unwrap().starts.push((entry.exp, at, now));
    }
    fn on_complete(&mut self, served: &Served) {
        self.0.lock().unwrap().served.push(*served);
    }
    fn on_withdraw(&mut self, entry: &Entry, at: NodeId, now: f64) {
        self.0.lock().unwrap().withdrawn.push((entry.exp, at, now));
    }
    fn on_route(&mut self, job: &Job, to: NodeId, now: f64) {
        self.0.lock().unwrap().routed.push((job.exp, job.visit, to, now));
    }
    fn on_enqueue(&mut self, entry: &Entry, at: NodeId, _exp: &ExpView) {
        self.0.lock().unwrap().joined.push((entry.exp, entry.visit, at));
    }
}

pub(super) const INC1: NodeId = 2;
pub(super) const INC2: NodeId = 3;

pub(super) fn five() -> (simlab::graph::Graph, simlab::parameters::Parameters, Vec<simlab::demand::DemandEvent>) {
    let lab = lab(&[STORE, CENTRIFUGE, ("Inc1", "single", "long", 5.0), ("Inc2", "single", "long", 5.0)]);
    let mut s = scenario(&lab, (0..5).map(|_| chain(0.0, &[("Single/Long", 100.0)], None)).collect());
    s.1.downtime = 50.0;
    assert_eq!((s.0.nodes[INC1].name.as_deref(), s.0.nodes[INC2].name.as_deref()), (Some("Inc1"), Some("Inc2")));
    s
}

/// Where experiment `e` incubated (its 100-minute visit).
pub(super) fn incubated_at(r: &Ran, e: usize) -> (NodeId, f64) {
    let v = r.of(e).into_iter().find(|v| v.end - v.start == 100.0).expect("it incubated");
    (v.node, v.start)
}

#[test]
fn a_failure_drains_the_pick_and_the_queue_back_through_routing() {
    let spy = Spy::default();
    let mut busy = Busy::new(4);
    let r = run_on(&spy, five(), &mut Failing::new(&mut busy, INC1, 2));
    let log = spy.0.lock().unwrap();
    for e in [2, 4] {
        assert!(log.routes.contains(&(e, INC1, vec![INC2])), "E{e} was not routed again from Inc1 with only Inc2 offered");
        assert_eq!(incubated_at(&r, e).0, INC2, "E{e}'s work landed on the instrument that failed");
    }
    assert!(!log.starts.contains(&(2, INC1, 103.0)), "the refused pick reached on_start");
    let f = &r.results.experiments.iter().find(|o| o.path.experiment_id == 2).expect("E2 ran").path.failures;
    assert_eq!((f.len(), f[0].node, f[0].time, f[0].end), (1, INC1, 103.0, 153.0));
    assert_eq!(f[0].latency, Some(incubated_at(&r, 2).1 - 103.0), "closed by E2's next start");
}

/// A rule that counts what is queued (the fair-share rules) is told when an entry leaves a queue
/// UNSERVED (rebuild slice 8): the refused pick E2 and the entry E4 waiting behind it, both at 103
/// on Inc1. Neither reached `on_start`, so without `on_withdraw` the rule would count them
/// backlogged at Inc1 for the rest of the run. A cloud refusal is reported by `on_complete`
/// instead, and not twice.
#[test]
fn an_entry_a_failure_moves_is_withdrawn_from_the_queue_it_left() {
    let spy = Spy::default();
    let mut busy = Busy::new(4);
    run_on(&spy, five(), &mut Failing::new(&mut busy, INC1, 2));
    let mut left = spy.0.lock().unwrap().withdrawn.clone();
    left.sort_by_key(|w| w.0);
    assert_eq!(left, vec![(2, INC1, 103.0), (4, INC1, 103.0)]);
    let cloud = Spy::default();
    run_on(&cloud, five(), &mut Fleet::new(4, vec![(INC1, 2)]));
    assert_eq!(cloud.0.lock().unwrap().withdrawn, vec![(4, INC1, 103.0)], "the refused E2 is reported by on_complete, not withdrawn too");
}

/// Down 103-153, then up: nothing starts on Inc1 in between, and it serves again after.
#[test]
fn the_failed_instrument_is_down_for_its_downtime_and_then_serves_again() {
    let mut busy = Busy::new(4);
    let r = run_on(&Spy::default(), five(), &mut Failing::new(&mut busy, INC1, 2));
    let on_inc1: Vec<f64> = r.rows.iter().filter(|v| v.node == INC1).map(|v| v.start).collect();
    assert!(on_inc1.iter().all(|&s| !(103.0..153.0).contains(&s)), "Inc1 served while down: {on_inc1:?}");
    assert!(on_inc1.iter().any(|&s| s >= 153.0), "Inc1 never served again after its repair: {on_inc1:?}");
    super::lab::assert_sane(&r);
}

/// The same failure, reported by the device instead (S-62): the fleet stand-in REFUSES Inc1's
/// second task. It is answered at its own instant as a drawn failure is, so the timetable and the
/// failure record are the drawn run's; the rule, which did see this start, is told it was not
/// performed (0 minutes).
#[test]
fn a_cloud_refusal_is_answered_as_a_drawn_failure_is() {
    let spy = Spy::default();
    let refused = run_on(&spy, five(), &mut Fleet::new(4, vec![(INC1, 2)]));
    let mut busy = Busy::new(4);
    let drawn = run_on(&Spy::default(), five(), &mut Failing::new(&mut busy, INC1, 2));
    assert_eq!(rows(&refused), rows(&drawn));
    assert_eq!(failures(&refused), failures(&drawn));
    let log = spy.0.lock().unwrap();
    let not_done: Vec<(usize, NodeId, f64)> = log.served.iter().filter(|s| !s.performed).map(|s| (s.entry.exp, s.node, s.minutes)).collect();
    assert_eq!(not_done, vec![(2, INC1, 0.0)]);
}

fn rows(r: &Ran) -> String {
    serde_json::to_string(&r.rows).expect("rows serialize")
}

fn failures(r: &Ran) -> String {
    serde_json::to_string(&r.results.failures).expect("failures serialize")
}

/// The ONLY instrument of a class fails (worked by hand): one Store, one Centrifuge, one `Inc`; two
/// one-step experiments at 0, incubate 100 each; `downtime` 50. E0 is retrieved 0-3 and its
/// first dispatch on Inc, at 3, fails: Inc is down 3-53. No other incubator exists, so E0 is not
/// carried anywhere: it waits in Inc's queue, as E1 does when it arrives at 6. At the repair FIFO
/// serves E0 first, 53-153, and E1 after, 153-253.
#[test]
fn a_job_whose_whole_class_is_down_waits_in_a_queue_for_the_repair() {
    let mut s = scenario(&super::lab::one(), (0..2).map(|_| chain(0.0, &[("Single/Long", 100.0)], None)).collect());
    s.1.downtime = 50.0;
    let inc = s.0.nodes.iter().position(|n| n.name.as_deref() == Some("Inc")).expect("the lab has Inc");
    let mut busy = Busy::new(3);
    let r = run_on(&Spy::default(), s, &mut Failing::new(&mut busy, inc, 1));
    assert_eq!((incubated_at(&r, 0), incubated_at(&r, 1)), ((inc, 53.0), (inc, 153.0)));
    let f = &r.results.experiments.iter().find(|o| o.path.experiment_id == 0).expect("E0 ran").path.failures;
    assert_eq!((f.len(), f[0].time, f[0].end, f[0].latency), (1, 3.0, 53.0, Some(50.0)));
    super::lab::assert_sane(&r);
}

/// Only a PROCESSING step draws a failure (S-61, kept from the old walk): at `fail_rate` 1 every
/// incubation fails until it is given up on, while the retrieval, the measurement and the return,
/// served by the same Store and Inc, are all performed. A core that drew at every service would
/// never get the plate out of storage.
#[test]
fn only_a_processing_step_draws_a_failure() {
    let mut s = scenario(&super::lab::one(), vec![chain(0.0, &[("Single/Long", 100.0)], None)]);
    (s.1.fail_rate, s.1.downtime) = (1.0, 10.0);
    let r = super::lab::run_local(&Spy::default(), s);
    assert_eq!(r.path(0), ["Store", "Inc", "Store"], "retrieve, measure, return; the incubation was never performed");
    let failures = &r.results.experiments[0].path.failures;
    assert_eq!(failures.len(), simlab::engine::core::MAX_ATTEMPTS as usize, "every attempt at the incubation failed");
    assert!(failures.iter().all(|f| r.graph.nodes[f.node].name.as_deref() == Some("Inc")));
}

/// Only a failure of an entry's OWN service counts toward `MAX_ATTEMPTS` (found at rebuild slice
/// 5b). On `one`, Inc fails its first 9 starts (downtime 10). The first 8 are E0's, so E0 is given
/// up on at its 8th; E1, waiting at Inc since 6, is drained by 7 of them and only moved. The 9th
/// is E1's own first start: one attempt, so it is routed again and incubates at its next start.
/// Counting the 7 drains as E1's attempts made that failure its 8th and gave E1 up too.
#[test]
fn a_waiter_moved_by_others_failures_is_never_given_up_on() {
    let mut s = scenario(&super::lab::one(), (0..2).map(|_| chain(0.0, &[("Single/Long", 100.0)], None)).collect());
    s.1.downtime = 10.0;
    let inc = s.0.nodes.iter().position(|n| n.name.as_deref() == Some("Inc")).expect("the lab has Inc");
    let mut busy = Busy::new(3);
    let mut devices = Failing::each(&mut busy, (1..=9).map(|k| (inc, k)).collect());
    let r = run_on(&Spy::default(), s, &mut devices);
    assert_eq!(r.results.abandoned, 1, "only E0's own eight failures give a visit up");
    assert_eq!(incubated_at(&r, 1).0, inc, "E1 incubated");
    assert!(r.of(0).iter().all(|v| v.end - v.start != 100.0), "E0's incubation was given up on");
}

/// A pinned entry (a retrieve at its plate's own storage) refused all 8 times is given up on,
/// and the rule is told it left its queue exactly once (rebuild slice 8): else it stays counted.
#[test]
fn a_pinned_entry_refused_to_the_limit_is_withdrawn_once() {
    let spy = Spy::default();
    let s = scenario(&super::lab::one(), vec![chain(0.0, &[("Single/Long", 100.0)], None)]);
    let r = run_on(&spy, s, &mut Fleet::new(3, (1..=8).map(|k| (0, k)).collect()));
    assert_eq!(r.results.abandoned, 1);
    let left: Vec<(usize, NodeId)> = spy.0.lock().unwrap().withdrawn.iter().map(|w| (w.0, w.1)).collect();
    assert_eq!(left, vec![(0, 0)]);
}

/// The routing commit (`Session::on_route`, issue #62): the rule hears every routing the engine
/// executes, at the instant it is made, before the job joins a queue. In the scenario above: each
/// plate's storage placement at admission (5 retrievals, the Store at 0), each incubation as worked
/// there (E0 Inc1 at 3, E1 Inc2 at 6, E2 Inc1 at 9, E3 Inc2 at 12, E4 Inc1 at 15), and the two
/// re-routes the failure at 103 makes (the pick E2, then E4 waiting behind it, to Inc2). Every
/// incubation joins the queue its latest routing named.
#[test]
fn every_routing_is_committed_to_the_rule_a_re_route_included() {
    let spy = Spy::default();
    let mut busy = Busy::new(4);
    run_on(&spy, five(), &mut Failing::new(&mut busy, INC1, 2));
    let log = spy.0.lock().unwrap();
    let of = |v: Visit| log.routed.iter().filter(|r| r.1 == v).map(|r| (r.0, r.2, r.3)).collect::<Vec<_>>();
    assert_eq!(of(Visit::Retrieve), (0..5).map(|e| (e, 0, 0.0)).collect::<Vec<_>>());
    let incubations = [(0, INC1, 3.0), (1, INC2, 6.0), (2, INC1, 9.0), (3, INC2, 12.0), (4, INC1, 15.0), (2, INC2, 103.0), (4, INC2, 103.0)];
    assert_eq!(of(Visit::Process), incubations);
    let joined: Vec<(usize, NodeId)> = log.joined.iter().filter(|j| j.1 == Visit::Process).map(|j| (j.0, j.2)).collect();
    assert_eq!(joined, [(0, INC1), (1, INC2), (2, INC1), (3, INC2), (4, INC1), (2, INC2), (4, INC2)]);
}
