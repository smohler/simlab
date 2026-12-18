//! A rule's run recorded as a timetable (`scheduler::planned::record`, `planning::Timetable`):
//! "plan the day with rule X" is X's run of the day with no failures, written down as each
//! instrument's sequence of entries, where each is routed and the order of admission.
//!
//! The day: the default generated lab, 150 experiments submitted together at minute 0
//! (`day_batch`), staffed round the clock, no failures and no random disposal.

use simlab::demand::{self, DemandEvent};
use simlab::engine;
use simlab::graph::Graph;
use simlab::parameters::Parameters;
use simlab::planning::Timetable;
use simlab::report::schedule;
use simlab::scheduler::{self, plan_day, Recorder};
use std::collections::HashSet;

/// A seeded day for `rule`, as every layer builds one: the inputs the rule reads are switched on.
pub fn day(rule: &str, seed: u64) -> (Graph, Parameters, Vec<DemandEvent>) {
    let p = Parameters { scheduler_type: rule.to_string(), total_experiments: 150, day_batch: Some(0.0), fail_rate: 0.0, trash_probability: 0.0, ..crate::harness::round_the_clock() };
    (Graph::build(&p), p.clone(), demand::generate(&p, seed))
}

fn plan(rule: &str, seed: u64) -> Timetable {
    let (g, p, ev) = day(rule, seed);
    plan_day(&g, &p, &ev, seed, &*scheduler::from_name(rule))
}

#[test]
fn the_recorded_timetable_of_a_seeded_day_is_stable_across_runs() {
    for rule in scheduler::names() {
        let (a, b) = (plan(rule, 11), plan(rule, 11));
        assert!(!a.is_empty(), "{rule}: nothing recorded");
        assert_eq!(a, b, "{rule}: two recordings of one seeded day differ");
        assert_eq!(a.source, rule);
    }
}

#[test]
fn a_recorded_timetable_round_trips_through_json() {
    let t = plan("srtf", 5);
    assert_eq!(Timetable::from_json(&t.to_json()), Ok(t));
}

/// The recording is the run itself: every experiment admitted once, each instrument's
/// entries in the order it started them, and each entry a visit the run's timetable shows.
#[test]
fn a_recorded_timetable_is_the_runs_own_order() {
    let (g, p, ev) = day("fcfs", 3);
    let rule = scheduler::from_name("fcfs");
    let recorder = Recorder::new(&*rule);
    let results = engine::run(&g, &p, &ev, 3, &recorder);
    let t = recorder.timetable();
    let mut admitted = t.admission.clone();
    admitted.sort_unstable();
    assert_eq!(admitted, (0..ev.len()).collect::<Vec<_>>(), "every experiment admitted once");
    let visits: HashSet<(usize, usize, u64)> = schedule::rows(&results, &g).iter().map(|r| (r.experiment_id, r.node, r.start.to_bits())).collect();
    for (&node, seq) in &t.sequences {
        let starts: Vec<f64> = seq.iter().map(|e| e.start.expect("a recorded start")).collect();
        assert!(starts.windows(2).all(|w| w[0] <= w[1]), "node {node}: not in start order");
        for e in seq {
            assert!(visits.contains(&(e.key.exp, node, e.start.unwrap().to_bits())), "{:?} at node {node} is no visit of the run", e.key);
        }
    }
}

/// The recorder only listens: every rule's recorded run is its plain run, outcome for outcome
/// (a hook it failed to pass on would change some rule's decisions).
#[test]
fn recording_a_rule_changes_nothing_it_does() {
    let outcomes = |r: &simlab::engine::Results| serde_json::to_string(&r.experiments).expect("outcomes serialize");
    for rule in scheduler::names() {
        let (g, p, ev) = day(rule, 13);
        let plain = scheduler::from_name(rule);
        let recorder = Recorder::new(&*plain);
        let (a, b) = (engine::run(&g, &p, &ev, 13, &*plain), engine::run(&g, &p, &ev, 13, &recorder));
        assert_eq!(outcomes(&a), outcomes(&b), "{rule}: recording changed its run");
    }
}
