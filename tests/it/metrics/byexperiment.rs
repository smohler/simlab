//! `Results.by_experiment`: each entry of an experiment file, by its own time to result.
//!
//! The bottleneck a class figure hides and the wait a whole-week average hides are what these
//! figures exist to show, so both are checked against the timetable (`--schedule`'s rows), never
//! against the code that computes them.

use crate::harness::{chain, file, run_with, Run, SEED};
use serde_json::{json, Value};

/// One bench, no transit: a store, one incubator, one reader (so nothing competes with the
/// incubator but incubations) and a bin.
const LAB: &str = r#"
[lab]
name = "one incubator"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Inc", type = "Incubator", capacity = "single", duration = "long", processing_time = 5.0 },
  { name = "Reader", type = "Plate reader", capacity = "single", duration = "long", processing_time = 5.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// One plate incubated for `minutes`, read for 5, with `extra` fields on the entry.
fn entry(minutes: f64, extra: Value) -> Value {
    let mut e = chain(0.0, &[("incubate", minutes)]);
    e["steps"][0]["type"] = "Incubator".into();
    e["measure_type"] = "Plate reader".into();
    e["measure_min"] = 5.0.into();
    e.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    e
}

fn run(entries: Vec<Value>, storage: usize) -> Run {
    run_with("fcfs", LAB, &file(entries), SEED, |p, _| p.storage_capacity = storage)
}

/// Each experiment's finish minus its submission, from the timetable, in order.
fn results_of(r: &Run, ids: impl Iterator<Item = usize>) -> Vec<f64> {
    let mut v: Vec<f64> = ids.map(|i| r.finish(i) - r.results.experiments.iter().find(|o| o.path.experiment_id == i).unwrap().requested).collect();
    v.sort_by(f64::total_cmp);
    v
}

/// **Scenario:** a named counted entry, a plain nameless one, a nameless counted one. By hand: the
/// first and third have rows, in file order, the third called by its place in the file.
#[test]
fn a_named_or_counted_entry_has_a_row_and_a_plain_one_has_none() {
    let r = run(vec![entry(60.0, json!({"name": "Long", "count": 3})), entry(5.0, json!({})), entry(5.0, json!({"count": 2}))], 5);
    let rows: Vec<_> = r.results.by_experiment.iter().map(|e| (e.entry, e.name.as_str(), e.experiments)).collect();
    assert_eq!(rows, [(0, "Long", 3), (2, "Experiment 3", 2)]);
}

/// **Scenario:** one storage slot; "First" (a 100-minute incubation) and "Second" (a 10-minute
/// one) both submitted at 0. Second cannot enter until First has left, so it waits at the gate for
/// all of First's stay: its result takes First's whole time and its own. The wait is in its time to
/// result and in its waiting, though `avg_time` leaves it out.
#[test]
fn time_to_result_counts_the_wait_for_storage() {
    let due = |m: f64| json!({"due_in": m});
    let named = |name: &str, m: f64, d: Value| { let mut e = entry(m, d); e["name"] = name.into(); e };
    let r = run(vec![named("First", 100.0, due(1000.0)), named("Second", 10.0, due(50.0))], 1);
    let [first, second] = &r.results.by_experiment[..] else { panic!("{:?}", r.results.by_experiment) };
    assert!(r.of(1)[0].start >= r.finish(0), "precondition: Second enters only when First has left");
    assert_eq!((first.avg_result_time, second.avg_result_time), (r.finish(0), r.finish(1)));
    assert_eq!((second.p90_result_time, second.avg_wait_time), (r.finish(1), r.finish(0)));
    assert_eq!((first.avg_wait_time, first.deadlines.met, second.deadlines.missed), (0.0, 1, 1));
}

/// **Scenario:** two counted entries queue at one incubator. Each row's average and 90th
/// percentile (the 18th of 20, the 9th of 10) are its own experiments', read off the timetable,
/// and the rows average to the week's own figures.
#[test]
fn each_entry_is_averaged_over_its_own_experiments() {
    let r = run(vec![entry(300.0, json!({"name": "A", "count": 20})), entry(700.0, json!({"name": "B", "count": 10}))], 50);
    let ids = |i: usize| r.results.experiments.iter().filter(move |o| o.entry == Some(i)).map(|o| o.path.experiment_id);
    for (i, n) in [(0, 20), (1, 10)] {
        let (row, times) = (&r.results.by_experiment[i], results_of(&r, ids(i)));
        assert_eq!((row.experiments, times.len()), (n, n));
        assert!((row.avg_result_time - times.iter().sum::<f64>() / n as f64).abs() < 1e-6);
        assert!((row.p90_result_time - times[n * 9 / 10 - 1]).abs() < 1e-6, "{} of {times:?}", row.p90_result_time);
    }
    let (w, week) = (&r.results.by_experiment, r.results.avg_time + r.results.avg_backlog_time);
    let mean = w.iter().map(|e| e.avg_result_time * e.experiments as f64).sum::<f64>() / 30.0;
    assert!((mean - week).abs() < 1e-6 && w[0].avg_wait_time > 0.0, "{mean} vs {week}");
}

/// The bottleneck the class hides: the incubator and the reader are one class, at very different
/// loads. Each type's busy minutes are its instrument's own, off the timetable; hour by hour too.
#[test]
fn the_types_of_a_class_read_their_own_instruments() {
    let r = run(vec![entry(300.0, json!({"name": "A", "count": 20}))], 50);
    let (from, to) = (r.results.experiments.iter().map(|o| o.arrival).fold(f64::MAX, f64::min), r.results.sim_span);
    let long: Vec<_> = r.results.type_use.iter().filter(|t| t.class == "Single/Long").collect();
    assert_eq!(long.iter().map(|t| t.instrument_type.as_deref()).collect::<Vec<_>>(), [Some("Incubator"), Some("Plate reader")]);
    for (t, name) in long.iter().zip(["Inc", "Reader"]) {
        let busy: f64 = r.at(name).iter().map(|v| v.end - v.start).sum();
        assert!((t.busy_pct - 100.0 * busy / (to - from)).abs() < 1e-6, "{name}: {}", t.busy_pct);
    }
    assert!(long[0].busy_pct > 10.0 * long[1].busy_pct, "precondition: the class average hides the difference");
    let class = r.results.class_use.iter().find(|c| c.class == "Single/Long").unwrap();
    assert!((class.busy_pct - (long[0].busy_pct + long[1].busy_pct) / 2.0).abs() < 1e-9);
    let at = r.results.type_use.iter().position(|t| t.instrument_type.as_deref() == Some("Incubator")).unwrap();
    let minutes: f64 = r.results.timeline.iter().scan(0.0, |t, s| Some(s.types[at] / 100.0 * (s.t - std::mem::replace(t, s.t)))).sum();
    assert!((minutes - 20.0 * 300.0).abs() < 1e-6, "{minutes}");
}

#[test]
fn a_generated_week_on_an_untyped_lab_has_neither() {
    let p = simlab::parameters::Parameters { total_experiments: 20, ..Default::default() };
    let g = simlab::graph::Graph::build(&p);
    let r = simlab::engine::run(&g, &p, &simlab::demand::generate(&p, 1), 1, &simlab::scheduler::Fcfs);
    assert!(r.by_experiment.is_empty() && r.type_use.is_empty() && r.timeline.iter().all(|s| s.types.is_empty()));
    assert!(serde_json::to_value(&r.experiments[0]).unwrap().get("entry").is_none());
}
