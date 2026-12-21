//! A step's `duration` as a distribution (`protocol::format::Step`): the plan plans its mean as a
//! DECLARED figure, and each visit is served by a draw from the step's own distribution, from a
//! stream of its own (`STEP_SEED_SALT`), on whatever instrument serves it, whatever that
//! instrument's own time. A file of fixed durations runs exactly as before. Each test but the
//! fixed timetable failed on the code before the feature (the file did not parse); the fixed
//! timetable pins that nothing changed for a file that declares no distribution.

use crate::harness::{SEED, params, run};
use simlab::protocol::{self, export};

/// One bench, 0.5 min between instruments: a storage incubator (1 min a visit), a liquid
/// handler whose OWN time is a distribution around 100 minutes, a shaker (5 min), a reader
/// (6 min) and a bin.
const LAB: &str = r#"
[lab]
name = "Spread"
[transit]
within_bench = 0.5
between_benches = 0.5
[[bench]]
name = "Pod"
instruments = [
  { name = "Incubator", capacity = "storage", processing_time = 1.0 },
  { name = "Handler", capacity = "multi", duration = "short", processing_time = { distribution = "normal", mean = 100.0, std_dev = 10.0 } },
  { name = "Shaker", capacity = "multi", duration = "long", processing_time = 5.0 },
  { name = "Reader", capacity = "single", duration = "long", processing_time = 6.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// `n` one-plate experiments, `gap` minutes apart, each one liquid step of `duration`.
fn week(n: usize, gap: f64, duration: serde_json::Value) -> String {
    let one = |i: usize| serde_json::json!({ "samples": 1, "submit_time": i as f64 * gap, "measure": [],
        "steps": [{ "kind": "Multi/Short", "samples": [0], "deps": [], "duration": duration }] });
    serde_json::json!({ "experiments": (0..n).map(one).collect::<Vec<_>>() }).to_string()
}

/// Every Handler visit's served minutes.
fn served_at_handler(experiments: &str) -> Vec<f64> {
    run("fcfs", LAB, experiments).at("Handler").iter().map(|r| r.end - r.start).collect()
}

/// A step declared uniform 10-20 runs every visit within [10, 20], and over 300 visits its mean
/// is near 15 (the standard error of the mean is 10 / sqrt(12 * 300) = 0.17 min, so 0.6 is
/// about 3.5 of them). The Handler's own normal(100, 10) is NOT what runs: the step's draw is
/// the served time, not scaled by the instrument's. The visits differ: a draw, not a mean.
#[test]
fn a_uniform_step_is_served_within_its_range_with_its_mean() {
    let uniform = serde_json::json!({ "distribution": "uniform", "min": 10, "max": 20 });
    let served = served_at_handler(&week(300, 30.0, uniform));
    assert_eq!(served.len(), 300);
    assert!(served.iter().all(|m| (10.0..=20.0).contains(m)), "a visit outside [10, 20]: {served:?}");
    let mean = served.iter().sum::<f64>() / served.len() as f64;
    assert!((mean - 15.0).abs() < 0.6, "mean {mean}, expected near 15");
    let (lo, hi) = served.iter().fold((f64::MAX, f64::MIN), |(l, h), &m| (l.min(m), h.max(m)));
    assert!(hi - lo > 8.0, "the visits barely vary ({lo} to {hi}): a mean served, not a draw");
}

/// The same file on the same seed draws the same minutes: the draw is keyed per experiment, step,
/// plate and visit, not taken from whatever ran before it.
#[test]
fn a_step_draw_is_reproducible_per_seed() {
    let normal = serde_json::json!({ "distribution": "normal", "mean": 30, "std_dev": 3 });
    let file = week(20, 60.0, normal);
    assert_eq!(served_at_handler(&file), served_at_handler(&file));
}

/// A file of fixed durations, worked by hand: the timetable it ran before step distributions.
///
/// Retrieval at the incubator 0 to 3 (1 min + 2 staging), 0.5 min to the Handler: its declared
/// 15 minutes run literally although the Handler's own time is normal(100, 10), 3.5 to 18.5.
/// 0.5 min to the Shaker, whose own 5 minutes the step's 0 asks for: 19 to 24. 0.5 min to the
/// Reader for the measurement, its own 6: 24.5 to 30.5. Home: 31 to 32.
#[test]
fn a_fixed_duration_timetable_is_unchanged() {
    let exp = r#"{"experiments":[{"samples":1,"steps":[
        {"kind":"Multi/Short","samples":[0],"deps":[],"duration":15},
        {"kind":"Multi/Long","samples":[0],"deps":[0],"duration":0}]}]}"#;
    let r = run("fcfs", LAB, exp);
    let rows: Vec<(String, f64, f64)> = r.of(0).iter().map(|v| (v.instrument.clone().unwrap_or_default(), v.start, v.end)).collect();
    let want = [("Incubator", 0.0, 3.0), ("Handler", 3.5, 18.5), ("Shaker", 19.0, 24.0), ("Reader", 24.5, 30.5), ("Incubator", 31.0, 32.0)];
    let want: Vec<(String, f64, f64)> = want.iter().map(|&(n, s, e)| (n.to_string(), s, e)).collect();
    assert_eq!(rows, want);
}

/// The error a file with this step `duration` is refused with.
fn refusal(duration: &str) -> String {
    let text = format!(r#"{{"experiments":[{{"samples":1,"steps":[{{"kind":"Multi/Short","samples":[0],"deps":[],"duration":{duration}}}]}}]}}"#);
    protocol::from_json(&text, &params("fcfs"), SEED).expect_err("the file is refused")
}

/// A bad distribution is refused with a message naming its step and the field at fault, and a
/// misspelled field is named rather than answered with "did not match any variant".
#[test]
fn a_bad_step_distribution_is_refused_by_name() {
    let backwards = refusal(r#"{"distribution":"uniform","min":20,"max":10}"#);
    assert!(backwards.contains("step 0") && backwards.contains("min (20) must be less than max (10)"), "{backwards}");
    let spread = refusal(r#"{"distribution":"normal","mean":30,"std_dev":-1}"#);
    assert!(spread.contains("std_dev"), "{spread}");
    let typo = refusal(r#"{"distribution":"uniform","min":10,"maxx":20}"#);
    assert!(typo.contains("maxx"), "{typo}");
    let family = refusal(r#"{"distribution":"weibull","mean":30}"#);
    assert!(family.contains("weibull"), "{family}");
}

/// Saved, a step's distribution is written back as the table it was declared as, not as its
/// mean, and the saved file runs exactly the timetable of the file it came from.
#[test]
fn a_step_distribution_is_written_back_on_save() {
    let file = week(5, 60.0, serde_json::json!({ "distribution": "uniform", "min": 10, "max": 20 }));
    let mut p = params("fcfs");
    let manifest = lab_manifest::parse(LAB).expect("lab");
    let (graph, events) = protocol::scenario(&mut p, &file, Some(&manifest), SEED).expect("file");
    let saved = export::to_text(&export::week(&events, (&graph, &p), SEED).expect("the week exports"));
    let back: serde_json::Value = serde_json::from_str(&saved).expect("the saved file reads");
    let declared = serde_json::json!({ "distribution": "uniform", "min": 10.0, "max": 20.0 });
    assert_eq!(back["experiments"][0]["steps"][0]["duration"], declared, "{saved}");
    let times = |text: &str| run("fcfs", LAB, text).rows.iter().map(|r| (r.experiment_id, r.start, r.end)).collect::<Vec<_>>();
    assert_eq!(times(&saved), times(&file));
}
