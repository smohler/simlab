//! Issue #25: an instrument's own hours, and starting only what finishes within them.

use crate::harness::{run, run_with, SEED};

/// An imager with hours of its own, and a 47-minute feeder that keeps office hours and starts
/// only what it can finish by 24:00.
const LAB: &str = r#"
[lab]
name = "Hours"
[transit]
within_bench = 0.5
between_benches = 0.5
[[bench]]
name = "Pod"
instruments = [
  { name = "Incubator", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Imager", capacity = "single", duration = "long", processing_time = 30.0, hours = "00:00-24:00" },
  { name = "Feeder", capacity = "multi", duration = "short", processing_time = 47.0, hours = "06:00-24:00", finish_in_hours = true },
  { name = "Bin", capacity = "trash" },
]
"#;

/// Image then feed, submitted at `at`.
fn plate(at: f64) -> String {
    format!(r#"{{"samples":1,"measure":[],"submit_time":{at},"steps":[{{"kind":"incubate","samples":[0],"deps":[]}},{{"kind":"liquid","samples":[0],"deps":[0]}}]}}"#)
}

/// Worked by hand: E0 at 0 is imaged 3.5-33.5 (the imager's hours are the whole day) and its
/// feed waits for the feeder's 06:00; E1 at 23:00 (1380) is imaged 1383.5-1413.5, and its feed,
/// joining at 1414, would end at 1461, past 24:00, so it waits for the next 06:00 (1800).
#[test]
fn a_feeder_keeps_its_hours_and_starts_only_what_ends_in_them() {
    let r = run("fcfs", LAB, &format!(r#"{{"experiments":[{},{}]}}"#, plate(0.0), plate(1380.0)));
    let image: Vec<f64> = r.at("Imager").iter().map(|v| v.start).collect();
    let feed: Vec<f64> = r.at("Feeder").iter().map(|v| v.start).collect();
    assert_eq!((image, feed), (vec![3.5, 1383.5], vec![360.0, 1800.0]));
}

/// The lab keeps 06:00-24:00 and the store states no hours of its own, so a plate submitted at
/// 01:00 is retrieved only at 06:00 (360-363), though the imager states the whole day. Imaged
/// 363.5-393.5, its feed joins at 394 and runs then, inside both the lab's hours and its own.
#[test]
fn an_instrument_without_hours_keeps_the_labs() {
    let r = run_with("fcfs", LAB, &format!(r#"{{"experiments":[{}]}}"#, plate(60.0)), SEED, |p, _| p.open_hour = 6.0);
    assert_eq!((r.at("Incubator")[0].start, r.at("Imager")[0].start, r.at("Feeder")[0].start), (360.0, 363.5, 394.0));
}
