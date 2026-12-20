//! `reinserted:<rule>`: plan the day with the rule, follow it, and at each failure repair the plan
//! by INSERTION (`planning::Insertion`): only the failed instrument's work that has not started
//! moves, each entry to the instrument of its pool and the place where inserting it costs least;
//! nothing else in the plan changes. The hand-worked cases are `planning`'s own
//! (`insertion/tests.rs`); here the repair runs through the full engine.
//!
//! The day is `timetable.rs`'s: the default generated lab, 150 experiments at minute 0.

use super::timetable::day;
use crate::harness::{self, file};
use simlab::engine::{self, Results};
use simlab::planning::{Key, Timetable, Violation};
use simlab::scheduler::{self, Planned, Recorder, Replanned, Scheduler};
use std::collections::{HashMap, HashSet};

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

fn routes(t: &Timetable) -> HashMap<Key, usize> {
    t.routes()
}

/// With no failure there is nothing to repair: the day is right-shift's, start for start.
#[test]
fn with_no_failures_insertion_repair_is_right_shift() {
    for name in scheduler::names() {
        let reinserted = Replanned::reinserting(scheduler::from_name(name));
        let (a, ta) = run(&reinserted, name, 21, (0.0, 0.0));
        let (b, tb) = run(&Planned::new(scheduler::from_name(name)), name, 21, (0.0, 0.0));
        assert_eq!(a.completed, 150, "{name}: precondition, the day finishes");
        assert!(reinserted.revisions().is_empty(), "{name}: repaired with no failure");
        assert!(outcomes(&a) == outcomes(&b) && ta.sequences == tb.sequences, "{name}: differs from right-shift");
        assert_eq!(reinserted.name(), format!("reinserted:{name}"));
        let repair = |r: &Results| r.plan.as_ref().map(|p| p.repair.clone());
        assert_eq!((repair(&a), repair(&b)), (Some("insertion".into()), Some("right-shift".into())), "{name}: the day's figures name its repair");
    }
}

/// Under failures every day finishes; every repaired plan places each operation once, on an
/// instrument that may serve it, with no cycle (`Problem::check` up to its last rule, the times:
/// the repair keeps the other instruments' planned starts, which the failure made stale); and
/// between one plan and the next only entries the plan gave an instrument that failed at that
/// instant changed instrument.
#[test]
fn under_failures_every_day_finishes_and_only_the_failed_instruments_work_moves() {
    let mut moved = 0;
    for name in scheduler::names() {
        for (failures, seed) in [((0.05, 120.0), 1), ((0.2, 240.0), 2)] {
            let reinserted = Replanned::reinserting(scheduler::from_name(name));
            let (r, _) = run(&reinserted, name, seed, failures);
            assert_eq!(r.completed, 150, "{name} {failures:?}");
            let (g, p, ev) = day(name, seed);
            let mut before = routes(&scheduler::plan_day(&g, &p, &ev, seed, &*scheduler::from_name(name)));
            for rev in reinserted.revisions() {
                assert!(matches!(rev.check, Ok(()) | Err(Violation::Early { .. })), "{name} {failures:?} at {}: {:?}", rev.at, rev.check);
                let failed: HashSet<usize> = r.experiments.iter().flat_map(|o| &o.path.failures).filter(|f| f.time == rev.at).map(|f| f.node).collect();
                let after = routes(&rev.plan);
                for (key, node) in after.iter().filter(|(k, n)| before.get(k).is_some_and(|b| b != *n)) {
                    assert!(failed.contains(&before[key]), "{name} {failures:?} at {}: {key:?} moved to {node} from {}, which did not fail", rev.at, before[key]);
                    moved += 1;
                }
                before = after;
            }
        }
    }
    assert!(moved > 300, "precondition: the repairs moved work between instruments ({moved})");
}

/// One seed, one day: every repair included.
#[test]
fn a_reinserted_day_is_the_same_for_the_same_seed() {
    let twice: Vec<_> = (0..2)
        .map(|_| {
            let reinserted = Replanned::reinserting(scheduler::from_name("srtf"));
            let (r, t) = run(&reinserted, "srtf", 6, (0.1, 60.0));
            (outcomes(&r), t, reinserted.revisions().into_iter().map(|r| (r.at, r.plan)).collect::<Vec<_>>())
        })
        .collect();
    assert!(!twice[0].2.is_empty(), "precondition: it repaired");
    assert!(twice[0] == twice[1]);
}

#[test]
fn a_reinserted_rule_is_named_for_its_planner_and_reads_what_it_reads() {
    let rule = scheduler::try_from_name("reinserted:edf").expect("a reinserted rule");
    assert_eq!(rule.name(), "reinserted:edf");
    assert_eq!(rule.needs(), scheduler::from_name("edf").needs());
    for bad in ["reinserted:nosuch", "reinserted:planned:srtf", "planned:reinserted:srtf", "reinserted:replanned:srtf"] {
        assert!(scheduler::try_from_name(bad).is_err(), "{bad}");
    }
}

/// Two incubators (type Incubator, 60 minutes) and two readers (type Reader, 10 minutes), all of
/// one class, so only their types keep them apart; incubators fail often and long. Every plan the
/// repair makes gives each incubation to an incubator and each reading to a reader (the engine
/// would refuse to follow it otherwise, and route the step elsewhere unannounced), and so does
/// the run.
#[test]
fn the_repair_never_gives_work_to_an_instrument_of_another_type() {
    let typed = |n: &str, t: &str, m: f64| format!("  {{ name = \"{n}\", capacity = \"single\", duration = \"long\", type = \"{t}\", processing_time = {m:?} }},\n");
    let rows = [typed("Cyt1", "Incubator", 60.0), typed("Cyt2", "Incubator", 60.0), typed("Spark1", "Reader", 10.0), typed("Spark2", "Reader", 10.0)].concat();
    let head = "[lab]\nname = \"typed\"\n[transit]\nwithin_bench = 1.0\nbetween_benches = 1.0\n[[bench]]\nname = \"A\"\ninstruments = [\n";
    let lab = format!("{head}  {{ name = \"Store\", capacity = \"single\", duration = \"short\", processing_time = 1.0 }},\n{rows}  {{ name = \"Bin\", capacity = \"trash\" }},\n]\n");
    let step = serde_json::json!({ "kind": "incubate", "samples": [0], "deps": [], "duration": 60.0, "type": "Incubator" });
    let one = serde_json::json!({ "samples": 1, "submit_time": 0.0, "steps": [step], "measure_min": 10.0, "measure_type": "Reader" });
    let mut p = harness::params("fcfs");
    let manifest = lab_manifest::parse(&lab).expect("the lab");
    let (g, events) = simlab::protocol::scenario(&mut p, &file(vec![one; 24]), Some(&manifest), 5).expect("the day");
    (p.fail_rate, p.downtime) = (0.3, 120.0);
    let reinserted = Replanned::reinserting(scheduler::from_name("fcfs"));
    let r = engine::run(&g, &p, &events, 5, &reinserted);
    assert_eq!(r.completed, 24);
    let kind = |n: usize| g.nodes[n].instrument_type.clone().unwrap_or_default();
    let mut moved = 0;
    let mut before = routes(&scheduler::plan_day(&g, &p, &events, 5, &*scheduler::from_name("fcfs")));
    for rev in reinserted.revisions() {
        for (&n, seq) in &rev.plan.sequences {
            let wanted = |k: &Key| match k.visit { simlab::planning::Visit::Process => "Incubator", simlab::planning::Visit::Measure => "Reader", _ => "" };
            assert!(seq.iter().all(|e| wanted(&e.key).is_empty() || kind(n) == wanted(&e.key)), "at {}: node {n} ({}) given {:?}", rev.at, kind(n), seq);
        }
        let after = routes(&rev.plan);
        moved += after.iter().filter(|(k, n)| before.get(k).is_some_and(|b| b != *n)).count();
        before = after;
    }
    assert!(moved > 0, "precondition: the repair moved work between instruments");
    let rows = simlab::report::schedule::rows(&r, &g);
    for v in rows.iter().filter(|v| v.instrument.as_deref().is_some_and(|n| n.starts_with("Cyt") || n.starts_with("Spark"))) {
        let minutes = if v.instrument.as_deref().is_some_and(|n| n.starts_with("Cyt")) { 60.0 } else { 10.0 };
        assert_eq!(v.end - v.start, minutes, "{:?}: a visit of another type", v.instrument);
    }
}

/// A day of 200 experiments of up to 4 plates and 4 steps, each step's minutes drawn uniform at
/// arrival, all submitted at minute 0, round the clock.
fn busy_day(rule: &str, seed: u64) -> (simlab::graph::Graph, simlab::parameters::Parameters, Vec<simlab::demand::DemandEvent>) {
    use simlab::distributions::{DistributionParams as P, DistributionType as T, TimingDistribution as D};
    let mut p = simlab::parameters::Parameters { scheduler_type: rule.into(), total_experiments: 200, samples_max: 4, steps_max: 4, ..harness::round_the_clock() };
    let spread = |m: f64| D::Full { dist_type: T::Uniform, params: P::Uniform { min: m / 25.0, max: 49.0 * m / 25.0 } };
    let m = [p.single_long_time.mean(), p.multi_short_time.mean(), p.multi_long_time.mean()];
    (p.single_long_time, p.multi_short_time, p.multi_long_time) = (spread(m[0]), spread(m[1]), spread(m[2]));
    let mut events = simlab::demand::generate(&p, seed);
    events.iter_mut().for_each(|e| e.time = 0.0);
    (simlab::graph::Graph::build(&p), p, events)
}

/// Regression: under a revised plan an entry can start away from where the latest plan puts it
/// (work on its way to the failed instrument that arrives after the repair is served there), and
/// the instrument the plan gave it moves on to its next entry, which may already wait there. With
/// nothing arriving to ask that instrument again it stayed idle beside it, and on these days the
/// whole lab stalled with 85 to 137 experiments unfinished. Every instrument is now asked again.
#[test]
fn no_instrument_stays_idle_beside_the_entry_its_revised_plan_serves_next() {
    for (rule, seed, q, down) in [("shortestqueue", 1009, 0.01, 30.0), ("sjf", 1003, 0.2, 30.0), ("balanced", 1002, 0.05, 30.0)] {
        let (g, mut p, events) = busy_day(rule, seed);
        let plan = scheduler::plan_day(&g, &p, &events, seed, &*scheduler::from_name(rule));
        (p.fail_rate, p.downtime) = (q, down);
        let form = scheduler::Form::of(&format!("reinserted:{rule}")).expect("a form").expect("resolves");
        let r = engine::run(&g, &p, &events, seed, &*form.following(plan));
        assert_eq!(r.completed, 200, "{rule} seed {seed} q {q} D {down}");
    }
}
