//! Q3 through the core: consecutive steps on one instrument park only when others wait there,
//! continue in place when nobody does, and a time-sensitive step is held in place. Every number
//! is worked by hand on [`one`] (one Store, one Centrifuge, one Inc; zero transit).
//!
//! The scenario is the textbook fcfs "late plate" one: L = E0 at 0, six consecutive incubate 100
//! steps; S = E1 at `t`, one incubate 10. L is retrieved 0-3 and incubates 3-103.

use super::lab::{chain, one, run_local, scenario, Ran};
use simlab::scheduler::{Fcfs, HoldCtx, Init, Scheduler, Session};

fn late_plate(t: f64, max_wait: Option<f64>) -> Vec<serde_json::Value> {
    vec![chain(0.0, &[("Single/Long", 100.0); 6], max_wait), chain(t, &[("Single/Long", 10.0)], None)]
}

/// S's incubation (10 min) on Inc.
fn s_start(r: &Ran) -> f64 {
    r.at("Inc").iter().find(|v| v.experiment_id == 1 && v.end - v.start == 10.0).expect("S incubates").start
}

/// t = 10: S is retrieved 10-13 and waits at Inc from 13. At 103 L's step 2 is routed to Inc
/// again with S waiting, so L parks (Store 103-104) and Inc serves S 103-113.
#[test]
fn a_plate_parks_between_two_steps_on_one_instrument_when_others_wait() {
    let r = run_local(&Fcfs, scenario(&one(), late_plate(10.0, None)));
    assert_eq!(s_start(&r), 103.0, "S waited since 13 and goes when L's step ends");
    let l = r.of(0);
    assert_eq!(r.path(0)[..4], ["Store", "Inc", "Store", "Inc"], "L passes back through storage");
    assert_eq!((l[2].arrive, l[2].start, l[2].end), (103.0, 103.0, 104.0), "the park: the Store's 1 min, at once");
    assert_eq!((l[3].arrive, l[3].start), (104.0, 113.0), "L is back at Inc at 104 and waits behind S");
}

/// t = 150: at 103 nobody waits at Inc, so L's step 2 continues in place (it joins at once, no
/// storage pass) and runs 103-203. S waits from 153; at 203 L parks and S starts.
#[test]
fn a_plate_continues_in_place_when_nobody_waits() {
    let r = run_local(&Fcfs, scenario(&one(), late_plate(150.0, None)));
    let l = r.of(0);
    assert_eq!(r.path(0)[..4], ["Store", "Inc", "Inc", "Store"], "no storage pass nobody benefits from");
    assert_eq!((l[2].arrive, l[2].start, l[2].end), (103.0, 103.0, 203.0));
    assert_eq!(s_start(&r), 203.0, "S starts when the step in progress at its arrival ends");
}

/// Every step of L declares `max_wait` 0: each is held in place, back to back, though S waits
/// from 13. L's measurement declares none, so with S waiting it parks, and S starts at 603.
#[test]
fn a_time_sensitive_step_is_held_in_place_by_default() {
    let r = run_local(&Fcfs, scenario(&one(), late_plate(10.0, Some(0.0))));
    let incubations: Vec<(f64, f64, f64)> = r.of(0).iter().filter(|v| v.end - v.start == 100.0).map(|v| (v.arrive, v.start, v.end)).collect();
    let back_to_back: Vec<(f64, f64, f64)> = (0..6).map(|i| (3.0 + 100.0 * i as f64, 3.0 + 100.0 * i as f64, 103.0 + 100.0 * i as f64)).collect();
    assert_eq!(incubations, back_to_back, "each held step starts the instant the last one ends");
    assert_eq!(s_start(&r), 603.0);
    assert_eq!(r.path(0)[7], "Store", "the untimed measurement parks while S waits");
}

/// A rule that never holds: `hold` is the rule's to answer, so L parks at 103 though its steps
/// are time-sensitive, exactly as an untimed L does.
#[test]
fn holding_is_the_rules_answer() {
    #[derive(Clone)]
    struct NeverHolds;
    impl Session for NeverHolds {
        fn hold(&self, _ctx: &HoldCtx) -> bool {
            false
        }
    }
    impl Scheduler for NeverHolds {
        fn name(&self) -> &'static str {
            "never-holds"
        }
        fn session(&self, _init: &Init) -> Box<dyn Session> {
            Box::new(NeverHolds)
        }
    }
    let r = run_local(&NeverHolds, scenario(&one(), late_plate(10.0, Some(0.0))));
    assert_eq!(s_start(&r), 103.0);
}

/// `Results.time_sensitive` (rebuild slice 5b): a time-sensitive step that cannot start at once
/// is counted late, by how far past its `max_wait` it started. On `one`: E0 at 0 incubates 100
/// (3-103). E1 at 1 is retrieved 3-6, spends 10 on the Centrifuge (6-16), and its incubation, which
/// declares `max_wait` 5, is ready at 16 but Inc is E0's until 103: one time-sensitive start,
/// late by 103 - 16 - 5 = 82 minutes.
#[test]
fn a_time_sensitive_step_that_waits_is_counted_late() {
    let late = serde_json::json!({ "samples": 1, "submit_time": 1.0, "steps": [
        { "kind": "Multi/Short", "samples": [0], "deps": [], "duration": 10.0 },
        { "kind": "Single/Long", "samples": [0], "deps": [0], "duration": 50.0, "max_wait": 5.0 } ] });
    let r = super::lab::run_local(&simlab::scheduler::Fcfs, super::lab::scenario(&super::lab::one(), vec![super::lab::chain(0.0, &[("Single/Long", 100.0)], None), late]));
    let ts = r.results.time_sensitive;
    assert_eq!((ts.steps, ts.late, ts.worst_lateness), (1, 1, 82.0));
}

/// A park is overhead (rebuild slice 12, user ruling): `avg_complexity` counts the plan's own
/// visits and leaves the park out. On the t = 10 scenario L parks once at 103; every other visit
/// is the plan's, so complexity is (visits - parks) / experiments.
#[test]
fn a_park_is_not_a_visit_of_the_plan() {
    let r = run_local(&Fcfs, scenario(&one(), late_plate(10.0, None)));
    let dots = r.results.experiments.iter().flat_map(|e| &e.path.dots);
    let (visits, parks) = dots.fold((0, 0), |(v, p), d| (v + d.arrivals.len(), p + d.parks.iter().filter(|&&x| x).count()));
    assert!(parks >= 1, "the scenario parks L at 103");
    assert_eq!(r.results.avg_complexity, (visits - parks) as f64 / 2.0);
}
