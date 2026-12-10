//! Issue #41: a batch may wait to fill. Issue #47: a batch instrument's fill.

use crate::harness::run;

/// A stainer that runs two plates together in 60 min, waiting `wait` minutes to fill. No
/// transit; the store takes 1 min a visit (plus 2 of staging on a retrieval).
fn lab(wait: &str) -> String {
    format!(r#"
[lab]
name = "Batch"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "Bench"
instruments = [
  {{ name = "Store", capacity = "single", duration = "short", processing_time = 1.0 }},
  {{ name = "Stainer", capacity = "multi", duration = "long", processing_time = 60.0, batch = 2{wait} }},
  {{ name = "Imager", capacity = "single", duration = "long", processing_time = 30.0 }},
  {{ name = "Bin", capacity = "trash" }},
]
"#)
}

/// Two plates submitted at 0 and 10, joining the stainer at 3 and 13.
fn plates() -> String {
    let one = |t: u32| format!(r#"{{"samples":1,"measure":[],"submit_time":{t},"steps":[{{"kind":"liquidslow","samples":[0],"deps":[]}}]}}"#);
    format!(r#"{{"experiments":[{},{}]}}"#, one(0), one(10))
}

fn runs(lab: &str) -> Vec<(f64, f64)> {
    run("fcfs", lab, &plates()).at("Stainer").iter().map(|v| (v.start, v.end)).collect()
}

/// Waiting up to 30 min, the first plate (joined at 3) is still waiting when the second joins
/// at 13: one full run, 13-73. Waiting 5, the first starts alone at 8 (3 + 5), 8-68, and the
/// second, alone and past its own 5 by then, runs 68-128. Without a wait (as before), the first
/// starts at once, 3-63, and the second 63-123.
#[test]
fn a_batch_waits_to_fill_up_to_its_wait() {
    assert_eq!(runs(&lab(", batch_wait = 30.0")), [(13.0, 73.0), (13.0, 73.0)]);
    assert_eq!(runs(&lab(", batch_wait = 5.0")), [(8.0, 68.0), (68.0, 128.0)]);
    assert_eq!(runs(&lab("")), [(3.0, 63.0), (63.0, 123.0)]);
}

/// The same three cases' fill: one full run (100%), two runs of one each (50%), and the same
/// without a wait. Time busy says none of it: the half-empty runs keep the stainer busy longer.
#[test]
fn a_batch_instruments_fill_is_reported() {
    let fill = |wait: &str| run("fcfs", &lab(wait), &plates()).results.batch_fill.iter().map(|b| (b.name.clone().unwrap(), b.runs, b.fill_pct)).collect::<Vec<_>>();
    assert_eq!(fill(", batch_wait = 30.0"), [("Stainer".to_string(), 1, 100.0)]);
    assert_eq!(fill(", batch_wait = 5.0"), [("Stainer".to_string(), 2, 50.0)]);
    assert_eq!(fill(""), [("Stainer".to_string(), 2, 50.0)]);
}
