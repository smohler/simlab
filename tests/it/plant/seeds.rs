//! Issue #33: a warm-up not counted, and one run's figures over several seeds.

use super::LAB;
use crate::harness::{run_with, SEED};

/// One image each, submitted at `at`.
fn plates(at: &[f64]) -> String {
    let one = |t: &f64| format!(r#"{{"samples":1,"measure":[],"submit_time":{t},"steps":[{{"name":"image","kind":"Single/Long","samples":[0],"deps":[],"expires":1}}]}}"#);
    format!(r#"{{"experiments":[{}]}}"#, at.iter().map(one).collect::<Vec<_>>().join(","))
}

/// Four plates at 0, 0, 100 and 200 with a warm-up of 150. Worked by hand: the second plate at 0
/// waits for the first's image and expires; all four run, but only the one at 200 is counted:
/// one experiment, one image, no expiry (the one that expired was in the warm-up).
#[test]
fn a_warm_up_runs_but_is_not_counted() {
    let r = run_with("fcfs", LAB, &plates(&[0.0, 0.0, 100.0, 200.0]), SEED, |p, _| p.warmup = 150.0);
    assert_eq!(r.at("Imager").len(), 3, "every plate in the lab ran: three imaged, one expired");
    assert_eq!((r.results.completed, r.results.expired), (1, 0));
    assert_eq!((r.results.by_step[0].visits, r.results.by_step[0].done), (1, 1));
}

/// An imager breaking down about once a day for two hours, imaging 47 plates a day (1 410 of its
/// 1 440 minutes) for 10 days, each image expiring at the end of its day:
/// each seed draws its own breakdowns, so the expired share differs by seed, and the spread
/// says so: its least is below its most, and the mean lies between.
#[test]
fn the_figures_spread_over_seeds() {
    let lab = LAB.replace(r#"type = "Imager", processing_time = 30.0 }"#, r#"type = "Imager", processing_time = 30.0, mtbf = 1440.0, repair = 120.0 }"#);
    let day: Vec<f64> = (0..10).flat_map(|d| std::iter::repeat_n(d as f64 * 1440.0, 47)).collect();
    let file = plates(&day).replace(r#""expires":1"#, r#""expires":1440"#);
    let runs: Vec<_> = (0..4).map(|s| run_with("fcfs", &lab, &file, SEED + s, |p, _| p.fail_rate = 0.0).results).collect();
    let figures = simlab::spread::figures(&runs);
    let expired = figures.iter().find(|f| f.name == "image: expired (%)").expect("a named step's row");
    assert!(expired.min < expired.max && expired.min <= expired.mean && expired.mean <= expired.max, "{expired:?}");
}
