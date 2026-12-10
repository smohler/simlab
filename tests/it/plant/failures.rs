//! Issue #29: failures per instrument, by step and by the clock.

use crate::harness::{run_with, SEED};

/// Two imagers; `extra` goes on the first.
fn lab(extra: &str) -> String {
    format!(r#"
[lab]
name = "Failures"
[[bench]]
name = "Pod"
instruments = [
  {{ name = "Incubator", capacity = "single", duration = "short", processing_time = 1.0 }},
  {{ name = "Imager A", capacity = "single", duration = "long", processing_time = 30.0{extra} }},
  {{ name = "Imager B", capacity = "single", duration = "long", processing_time = 30.0, fail_rate = 0.0 }},
  {{ name = "Bin", capacity = "trash" }},
]
"#)
}

/// `n` one-image plates, a day apart.
fn daily(n: usize) -> String {
    let one = |d: usize| format!(r#"{{"samples":1,"measure":[],"submit_time":{},"steps":[{{"kind":"incubate","samples":[0],"deps":[]}}]}}"#, d * 1440);
    format!(r#"{{"experiments":[{}]}}"#, (0..n).map(one).collect::<Vec<_>>().join(","))
}

/// A run's fail_rate of 1 fails every step, except on an instrument that states 0: with Imager A
/// at 0 too, nothing fails; with A at the run's rate, every image A takes fails and B serves it.
#[test]
fn an_instruments_own_rate_replaces_the_runs() {
    let run = |extra: &str| run_with("fcfs", &lab(extra), &daily(3), SEED, |p, _| p.fail_rate = 1.0);
    assert!(run(", fail_rate = 0.0").results.failures.is_empty());
    let r = run("");
    assert!(!r.results.failures.is_empty());
    assert_eq!(r.at("Imager B").len(), 3, "every image ends on B");
}

/// An imager that breaks down about once a month (mtbf 43 200 min) for a day, over a year of
/// one image a day, with the run's own fail_rate at 0: about 12 breakdowns, each a day long,
/// however few steps it runs; the other imager, stating nothing and the run's 0, never fails.
#[test]
fn an_mtbf_breaks_an_instrument_by_the_clock() {
    let r = run_with("fcfs", &lab(r#", mtbf = 43200.0, repair = 1440.0"#), &daily(365), SEED, |p, _| p.fail_rate = 0.0);
    let b = &r.results.breakdowns;
    assert!((6..=20).contains(&b.len()), "{} breakdowns in a year", b.len());
    assert!(b.iter().all(|x| x.node == 1 && (x.end - x.start - 1440.0).abs() < 1e-9), "{b:?}");
    assert!(r.results.failures.is_empty(), "no step-drawn failure on either");
    let during = |t: f64| b.iter().any(|x| x.start <= t && t < x.end);
    assert!(r.at("Imager A").iter().all(|v| !during(v.start)), "A starts nothing while down");
}
