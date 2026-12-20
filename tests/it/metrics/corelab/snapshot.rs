//! Snapshots (`engine::snapshot`, issue #79): a seeded week stopped at an instant and continued
//! as a run of its own. Continued under the same rule and parameters it IS the run: its `Results`
//! as JSON equal the uninterrupted run's, byte for byte, under every rule, on the statistical
//! facility and on the small example lab with carriers and an incubator that breaks down. With
//! failures off it differs from the run only after the instant.

use simlab::demand::DemandEvent;
use simlab::engine::{self, Continue, Results};
use simlab::graph::Graph;
use simlab::parameters::Parameters;
use simlab::scheduler::{from_name, names, Scheduler};

const SEED: u64 = 23;

/// A week of the statistical facility, with failures.
fn facility(rule: &str) -> (Graph, Parameters, Vec<DemandEvent>) {
    let p = Parameters { total_experiments: 80, day_batch: Some(0.0), samples_max: 3, steps_max: 4, fail_rate: 0.1, scheduler_type: rule.into(), ..crate::harness::round_the_clock() };
    (Graph::build(&p), p.clone(), simlab::demand::generate(&p, SEED))
}

/// A week of the small example lab with an arm per bench and one person for the whole lab (as
/// `carry.rs` has it), failing services, and an incubator that breaks down about once a day.
fn carried(rule: &str) -> Option<(Graph, Parameters, Vec<DemandEvent>)> {
    let arms = ["Prep", "Incubation", "Readout"].map(|b| format!("[[carrier]]\nname = \"Arm {b}\"\nkind = \"robot\"\ncount = 1\nbenches = [\"{b}\"]\n")).concat();
    let small = std::fs::read_to_string("labs/small.toml").expect("the example lab");
    let small = small.replace("{ name = \"CO2 Incubator A\",", "{ name = \"CO2 Incubator A\", mtbf = 1440.0, repair = 90.0,");
    let manifest = lab_manifest::parse(&format!("{arms}[[carrier]]\nname = \"Tech\"\nkind = \"person\"\ncount = 1\n{small}")).expect("valid lab");
    let mut p = Parameters { total_experiments: 120, day_batch: Some(0.0), samples_max: 3, steps_max: 3, fail_rate: 0.1, scheduler_type: rule.into(), ..crate::harness::round_the_clock() };
    // rms and dms rank recurring tasks, which a generated week has none of: they refuse it.
    let (g, events) = simlab::labweek::scenario(&manifest, &mut p, SEED).ok()?;
    Some((g, p, events))
}

fn json(r: &Results) -> String {
    serde_json::to_string(r).expect("results serialize")
}

/// The run of `week` under `rule`, and the continuation of its snapshot at `at`.
fn both(week: &(Graph, Parameters, Vec<DemandEvent>), rule: &dyn Scheduler, at: f64, failures: bool) -> (Results, Results) {
    let (g, p, events) = week;
    let run = engine::run(g, p, events, SEED, rule);
    let snapshot = engine::snapshot(g, p, events, SEED, rule, at);
    assert!(snapshot.now() <= at, "a snapshot at {at} has run to {}", snapshot.now());
    (run, snapshot.resume(rule, Continue { params: p, failures }))
}

#[test]
fn a_snapshot_continued_under_its_rule_is_the_run_itself_under_every_rule() {
    for name in names() {
        let rule = from_name(name);
        let weeks = [Some(facility(name)), carried(name)];
        for (lab, week) in ["facility", "small, carried"].iter().zip(weeks.iter()) {
            let Some(week) = week else { continue };
            let (g, p, events) = week;
            let whole = json(&engine::run(g, p, events, SEED, rule.as_ref()));
            let span: f64 = serde_json::from_str::<serde_json::Value>(&whole).unwrap()["sim_span"].as_f64().unwrap();
            for at in [0.0, 0.05 * span, 0.3 * span, 0.7 * span] {
                let snapshot = engine::snapshot(g, p, events, SEED, rule.as_ref(), at);
                let again = snapshot.resume(rule.as_ref(), Continue { params: p, failures: true });
                assert!(json(&again) == whole, "{lab}, {name}: the snapshot at {at} continued differs from the run");
            }
        }
    }
}

#[test]
fn one_snapshot_continues_any_number_of_times_each_the_same() {
    let week = carried("cfs").expect("the carried week");
    let rule = from_name("cfs");
    let (g, p, events) = &week;
    let snapshot = engine::snapshot(g, p, events, SEED, rule.as_ref(), 2000.0);
    let how = Continue { params: p, failures: true };
    let first = json(&snapshot.resume(rule.as_ref(), how));
    assert_eq!(json(&snapshot.resume(rule.as_ref(), how)), first);
    assert_ne!(json(&snapshot.resume(rule.as_ref(), Continue { failures: false, ..how })), first);
    assert_eq!(json(&snapshot.resume(rule.as_ref(), how)), first, "a continuation with failures off left the snapshot as it was");
}

/// Every visit that ended by `at`: (experiment, plate, visit, instrument, arrival, departure).
fn ended_by(r: &Results, at: f64) -> Vec<(usize, usize, usize, usize, u64, u64)> {
    let mut v: Vec<_> = r.experiments.iter().flat_map(|o| &o.path.dots).flat_map(|d| {
        (0..d.departures.len()).filter(move |&i| d.departures[i] <= at).map(move |i| (d.experiment_id, d.dot_id, i, d.steps[i], d.arrivals[i].to_bits(), d.departures[i].to_bits()))
    }).collect();
    v.sort_unstable();
    v
}

fn failures(r: &Results) -> Vec<f64> {
    let services = r.experiments.iter().flat_map(|o| &o.path.failures).map(|f| f.time);
    services.chain(r.breakdowns.iter().map(|b| b.start)).collect()
}

#[test]
fn with_failures_off_a_continuation_differs_from_the_run_only_after_the_instant() {
    for name in ["fcfs", "sjf", "cfs", "random"] {
        let week = carried(name).expect("the carried week");
        let at = 1500.0;
        let (run, calm) = both(&week, from_name(name).as_ref(), at, false);
        assert_eq!(calm.completed, run.completed, "{name}: every experiment still finishes");
        assert!(!ended_by(&run, at).is_empty(), "{name}: visits ended before the instant");
        assert_eq!(ended_by(&calm, at), ended_by(&run, at), "{name}: the run up to the instant");
        assert!(failures(&run).iter().any(|&t| t > at), "{name}: the run fails after the instant, so the test bites");
        assert!(failures(&calm).iter().all(|&t| t <= at), "{name}: nothing fails after the instant");
        assert!(failures(&calm).iter().any(|&t| t <= at), "{name}: what failed before the instant stays in the record");
        assert_ne!(json(&calm), json(&run), "{name}");
    }
}

/// A rule with no state of its own decides the same whether its session ran from the start or
/// opened at the instant: fcfs continued under a fresh fcfs session is the run itself.
#[test]
fn a_stateless_rule_opened_at_the_instant_continues_as_the_run() {
    let week = carried("fcfs").expect("the carried week");
    let (g, p, events) = &week;
    let fcfs = from_name("fcfs");
    let whole = json(&engine::run(g, p, events, SEED, fcfs.as_ref()));
    for at in [0.0, 700.0, 3000.0] {
        let snapshot = engine::snapshot(g, p, events, SEED, fcfs.as_ref(), at);
        assert!(json(&snapshot.resume_under(fcfs.as_ref(), Continue { params: p, failures: true })) == whole, "at {at}");
    }
}

/// Continued under ANOTHER rule, every experiment still finishes, and what ended by the instant
/// is the run's own.
#[test]
fn a_snapshot_continues_under_another_rule() {
    let week = carried("fcfs").expect("the carried week");
    let (g, p, events) = &week;
    let (fcfs, at) = (from_name("fcfs"), 1500.0);
    let run = engine::run(g, p, events, SEED, fcfs.as_ref());
    let snapshot = engine::snapshot(g, p, events, SEED, fcfs.as_ref(), at);
    for name in names() {
        let other = from_name(name);
        let Some(_) = carried(name) else { continue };
        let r = snapshot.resume_under(other.as_ref(), Continue { params: p, failures: false });
        assert_eq!(r.completed, run.completed, "{name}");
        assert_eq!(ended_by(&r, at), ended_by(&run, at), "{name}");
    }
}

/// A recorded run's copy writes into a timetable of its own: continuing a snapshot leaves the
/// run's recording as it was at the instant.
#[test]
fn a_continuation_of_a_recorded_run_leaves_the_runs_recording_as_it_was() {
    let week = facility("fcfs");
    let (g, p, events) = &week;
    let fcfs = from_name("fcfs");
    let recorder = simlab::scheduler::Recorder::new(fcfs.as_ref());
    let snapshot = engine::snapshot(g, p, events, SEED, &recorder, 100.0);
    let so_far = recorder.timetable();
    assert!(!so_far.is_empty(), "the run recorded starts before the instant");
    snapshot.resume(&recorder, Continue { params: p, failures: true });
    assert_eq!(recorder.timetable(), so_far);
}

#[test]
#[should_panic(expected = "resumes under the rule it was taken under")]
fn a_snapshot_resumed_under_another_rule_by_mistake_is_refused() {
    let week = facility("fcfs");
    let (g, p, events) = &week;
    let snapshot = engine::snapshot(g, p, events, SEED, from_name("fcfs").as_ref(), 500.0);
    snapshot.resume(from_name("sjf").as_ref(), Continue { params: p, failures: true });
}
