//! `replanned:<rule>`: plan the day with the rule, follow it, and at each failure plan the rest
//! of the day again with the SIMULATION planner (`scheduler::planned::replan`): a copy of the run
//! continued under the rule from that instant with failures off, recorded.
//!
//! The day is `timetable.rs`'s: the default generated lab, 150 experiments at minute 0.

use super::timetable::day;
use simlab::engine::{self, Continue, Results};
use simlab::planning::{Budget, Planner, Timetable};
use simlab::scheduler::{self, Following, Planned, Recorder, Replanned, Scheduler, Simulation};
use std::collections::HashMap;

/// `rule`'s run of the day under `failures` (rate, downtime), and the timetable it produced.
fn run(rule: &dyn Scheduler, name: &str, seed: u64, failures: (f64, f64)) -> (Results, Timetable) {
    let (g, mut p, ev) = day(name, seed);
    (p.fail_rate, p.downtime) = failures;
    let recorder = Recorder::new(rule);
    (engine::run(&g, &p, &ev, seed, &recorder), recorder.timetable())
}

fn outcomes(r: &Results) -> String {
    serde_json::to_string(&r.experiments).expect("outcomes serialize")
}

/// With no failure there is nothing to re-plan: the day is the planned rule's, start for start.
#[test]
fn with_no_failures_replanning_is_right_shift() {
    for name in scheduler::names() {
        let replanned = Replanned::new(scheduler::from_name(name));
        let (a, ta) = run(&replanned, name, 21, (0.0, 0.0));
        let (b, tb) = run(&Planned::new(scheduler::from_name(name)), name, 21, (0.0, 0.0));
        assert_eq!(a.completed, 150, "{name}: precondition, the day finishes");
        assert!(replanned.revisions().is_empty(), "{name}: re-planned with no failure");
        assert!(outcomes(&a) == outcomes(&b) && ta.sequences == tb.sequences, "{name}: differs from right-shift");
    }
}

/// Under failures every day finishes, it re-plans, and every plan it makes satisfies the problem
/// of the rest of the day it was made for (fixed, bound and down work, sync and transit).
#[test]
fn under_failures_every_day_finishes_and_every_replan_satisfies_its_problem() {
    let mut replans = 0;
    for name in scheduler::names() {
        for (failures, seed) in [((0.05, 120.0), 1), ((0.2, 240.0), 2)] {
            let replanned = Replanned::new(scheduler::from_name(name));
            assert_eq!(run(&replanned, name, seed, failures).0.completed, 150, "{name} {failures:?}");
            for r in replanned.revisions() {
                assert_eq!(r.check, Ok(()), "{name} {failures:?}: the re-plan at {}", r.at);
                replans += 1;
            }
        }
    }
    assert!(replans > 300, "precondition: the days re-planned often ({replans})");
}

/// After the last failure nothing disturbs the last plan, so the run IS that plan: every entry
/// starts where and when it planned, and nothing starts after that failure that it did not plan.
#[test]
fn after_the_last_failure_the_run_is_its_last_plan() {
    for name in ["fcfs", "srtf", "edf", "heft", "lottery", "wfq", "car"] {
        let replanned = Replanned::new(scheduler::from_name(name));
        let (_, done) = run(&replanned, name, 3, (0.05, 120.0));
        let last = replanned.revisions().pop().expect("precondition: a failure");
        let planned: HashMap<_, _> = last.plan.sequences.iter().flat_map(|(&n, s)| s.iter().map(move |e| (e.key, (n, e.start)))).collect();
        let started: HashMap<_, _> = done.sequences.iter().flat_map(|(&n, s)| s.iter().map(move |e| (e.key, (n, e.start)))).collect();
        assert!(planned.len() >= 10, "{name}: precondition, the last plan holds the rest of the day");
        for (key, at) in &planned {
            assert_eq!(started.get(key), Some(at), "{name}: {key:?} did not start as planned at {}", last.at);
        }
        let unplanned = started.iter().filter(|(k, (_, s))| s.is_some_and(|s| s > last.at) && !planned.contains_key(k));
        assert_eq!(unplanned.count(), 0, "{name}: work started after the last failure that its plan did not hold");
    }
}

/// The simulation planner under rule X, from a snapshot taken after failures, gives X's own
/// failure-free continuation: the plan satisfies the rest of the day's problem, and followed
/// from that instant it reproduces X's continuation with failures off, outcome for outcome.
#[test]
fn the_simulation_planner_gives_the_rules_own_failure_free_continuation() {
    for name in ["fcfs", "srtf", "edf", "heft", "balanced"] {
        let (g, mut p, ev) = day(name, 4);
        (p.fail_rate, p.downtime) = (0.1, 90.0);
        let rule = scheduler::from_name(name);
        let snap = engine::snapshot(&g, &p, &ev, 4, &*rule, 120.0);
        let problem = snap.problem();
        assert!(problem.ops.iter().any(|o| o.status != simlab::planning::Status::Open), "{name}: precondition, the snapshot has state");
        let plan = Simulation { snapshot: &snap, rule: &*rule }.plan(&problem, None, Budget { seconds: 1.0 });
        assert_eq!(problem.check(&plan), Ok(()), "{name}");
        let calm = Continue { params: &p, failures: false };
        let own = snap.resume_under(&*rule, calm);
        let followed = snap.resume_under(&Following::new(plan), calm);
        assert_eq!(outcomes(&own), outcomes(&followed), "{name}: the plan is not the rule's continuation");
    }
}

/// One seed, one day: every re-plan included.
#[test]
fn a_replanned_day_is_the_same_for_the_same_seed() {
    let twice: Vec<_> = (0..2).map(|_| {
        let replanned = Replanned::new(scheduler::from_name("srtf"));
        let (r, t) = run(&replanned, "srtf", 6, (0.1, 60.0));
        (outcomes(&r), t, replanned.revisions().into_iter().map(|r| (r.at, r.plan)).collect::<Vec<_>>())
    }).collect();
    assert!(!twice[0].2.is_empty(), "precondition: it re-planned");
    assert!(twice[0] == twice[1]);
}

#[test]
fn a_replanned_rule_is_named_for_its_planner_and_reads_what_it_reads() {
    let rule = scheduler::try_from_name("replanned:edf").expect("a re-planned rule");
    assert_eq!(rule.name(), "replanned:edf");
    assert_eq!(rule.needs(), scheduler::from_name("edf").needs());
    for bad in ["replanned:nosuch", "replanned:planned:srtf", "planned:replanned:srtf", "replanned:replanned:srtf"] {
        assert!(scheduler::try_from_name(bad).is_err(), "{bad}");
    }
}

/// A rule that keeps a timetable, re-plans, and sends every step to its first candidate.
#[derive(Clone)]
struct First;

impl Scheduler for First {
    fn name(&self) -> &'static str {
        "first"
    }

    fn session(&self, _init: &scheduler::Init) -> Box<dyn scheduler::Session> {
        Box::new(First)
    }
}

impl scheduler::Session for First {
    fn route(&self, ctx: &scheduler::RouteCtx, _rng: &mut dyn rand::RngCore) -> usize {
        ctx.candidates[0].node
    }

    fn timetable(&self) -> bool {
        true
    }

    fn replans(&self) -> bool {
        true
    }
}

/// Regression: work a failure moves under a re-planning timetable comes back to the failed
/// instrument's door and is routed again from there. A rule that routes it back to that down
/// instrument (here, its first candidate) had it arrive again at the same instant, at no transit,
/// and be routed again, forever: the run hung. Routed back to where it stands, it waits there for
/// the repair.
#[test]
fn work_routed_back_to_the_down_instrument_it_stands_at_waits_there() {
    let (mut g, p, ev) = day("fcfs", 2);
    let traits = g.nodes.iter().find(|n| n.traits.capacity == simlab::graph::NodeCapacity::SingleSample && n.traits != simlab::graph::STORAGE_TRAITS).expect("a single-plate class").traits;
    let first = g.nodes.iter().find(|n| n.traits == traits).expect("its first instrument").id;
    assert!(g.nodes.iter().filter(|n| n.traits == traits).count() > 1, "precondition: another instrument of the class");
    g.nodes[first].ops.fail_rate = Some(1.0);
    let r = engine::run(&g, &p, &ev, 2, &First);
    assert_eq!(r.completed, 150);
    assert!(r.experiments.iter().any(|o| !o.path.failures.is_empty()), "precondition: it failed");
}
