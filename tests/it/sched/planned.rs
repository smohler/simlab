//! `planned:<rule>`: plan the day with the rule (its run with no failures, recorded as a
//! timetable), then follow that timetable with right-shift repair (`scheduler::planned`).
//!
//! The day is `timetable.rs`'s: the default generated lab, 150 experiments at minute 0, round
//! the clock. With no failures the plan is exactly what the rule did, so following it must do
//! exactly that again, start for start; under failures every later entry shifts right, and
//! every run must still finish (no instrument waits for an entry that cannot come).

use super::timetable::day;
use simlab::engine::{self, Results};
use simlab::planning::Timetable;
use simlab::scheduler::{self, Following, Planned, Recorder, Scheduler};

/// `rule`'s run of the day, and the timetable it produced (planned starts included).
fn run(rule: &dyn Scheduler, name: &str, seed: u64, failures: (f64, f64)) -> (Results, Timetable) {
    let (g, mut p, ev) = day(name, seed);
    (p.fail_rate, p.downtime) = failures;
    let recorder = Recorder::new(rule);
    let results = engine::run(&g, &p, &ev, seed, &recorder);
    (results, recorder.timetable())
}

/// Everything a run did: each instrument's starts in order, the admission order, the outcomes.
fn did(r: &(Results, Timetable)) -> (std::collections::BTreeMap<usize, Vec<simlab::planning::Planned>>, Vec<usize>, String) {
    let outcomes = serde_json::to_string(&r.0.experiments).expect("outcomes serialize");
    (r.1.sequences.clone(), r.1.admission.clone(), outcomes)
}

#[test]
fn following_any_rules_own_timetable_with_no_failures_reproduces_its_run_exactly() {
    for name in scheduler::names() {
        let rule = scheduler::from_name(name);
        let own = run(&*rule, name, 21, (0.0, 0.0));
        let followed = run(&Planned::new(scheduler::from_name(name)), name, 21, (0.0, 0.0));
        assert_eq!(own.0.completed, 150, "{name}: precondition, the day finishes");
        assert!(did(&own) == did(&followed), "{name}: following its own timetable did not reproduce its run");
    }
}

#[test]
fn under_failures_every_followed_day_finishes() {
    let mut failed = 0;
    for name in scheduler::names() {
        for (rate, repair) in [(0.02, 30.0), (0.05, 120.0), (0.1, 60.0), (0.2, 240.0)] {
            for seed in 1..=4 {
                let (results, _) = run(&Planned::new(scheduler::from_name(name)), name, seed, (rate, repair));
                assert_eq!(results.completed, 150, "{name} rate {rate} repair {repair} seed {seed}");
                failed += results.experiments.iter().map(|o| o.path.failures.len()).sum::<usize>();
            }
        }
    }
    assert!(failed > 1000, "precondition: the days failed often ({failed} failures)");
}

#[test]
fn a_planned_rule_is_named_for_its_planner_and_reads_what_it_reads() {
    let rule = scheduler::try_from_name("planned:edf").expect("a planned rule");
    assert_eq!(rule.name(), "planned:edf");
    assert_eq!(rule.needs(), scheduler::from_name("edf").needs());
    assert!(scheduler::try_from_name("planned:nosuch").is_err());
    assert!(scheduler::try_from_name("planned:planned:srtf").is_err());
}

/// A day planned once, saved and loaded, is followed as the planned rule follows it.
#[test]
fn a_saved_timetable_is_followed_as_the_planned_rule_follows_it() {
    let (g, p, ev) = day("srtf", 8);
    let plan = scheduler::plan_day(&g, &p, &ev, 8, &*scheduler::from_name("srtf"));
    let loaded = Timetable::from_json(&plan.to_json()).expect("loads");
    let from_file = run(&Following::new(loaded), "srtf", 8, (0.05, 60.0));
    let planned = run(&Planned::new(scheduler::from_name("srtf")), "srtf", 8, (0.05, 60.0));
    assert!(did(&from_file) == did(&planned));
    assert_eq!(Following::new(plan).name(), "planned:srtf");
}

/// Right-shift keeps the ORDER: under failures, every instrument (storage aside, which serves
/// the first planned plate waiting and never waits) starts its planned entries in the plan's
/// order, whatever the delays.
#[test]
fn under_failures_each_instrument_keeps_its_planned_order() {
    for name in scheduler::names() {
        for seed in 1..=3 {
            let (g, p, ev) = day(name, seed);
            let plan = scheduler::plan_day(&g, &p, &ev, seed, &*scheduler::from_name(name));
            let (_, done) = run(&Following::new(plan.clone()), name, seed, (0.05, 120.0));
            for (&node, seq) in plan.sequences.iter().filter(|(n, _)| g.nodes[**n].traits != simlab::graph::STORAGE_TRAITS) {
                let planned: Vec<_> = seq.iter().map(|e| e.key).collect();
                let started: Vec<_> = done.sequence(node).iter().map(|e| e.key).filter(|k| planned.contains(k)).collect();
                let kept: Vec<_> = planned.iter().filter(|k| started.contains(k)).copied().collect();
                assert_eq!(started, kept, "{name} seed {seed}: node {node} left its planned order");
            }
        }
    }
}
