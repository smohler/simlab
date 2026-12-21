//! Issue #24: a step released at its declared time, and `repeat`.

use super::LAB;
use crate::harness::run;

/// One plate imaged at 06:00 on three days: `repeat` every 1440 minutes, three times, each copy
/// released 360 minutes into its day.
///
/// Worked by hand: retrieval at 0 (1 min + 2 staging) leaves the plate at the incubator at 3;
/// day 0's image is released at 360, joins the imager after 0.5 min and starts at 360.5. Done at
/// 390.5, day 1's copy waits for 1800: the plate goes home meanwhile (0.5 min, then a 1-minute
/// park at the incubator), and starts again at 1800.5; day 2's at 3240.5.
#[test]
fn a_repeated_step_starts_at_each_release() {
    let exp = r#"{"experiments":[{"samples":1,"measure":[],"repeat":{"every":1440,"times":3},
        "steps":[{"name":"image","kind":"Single/Long","type":"Imager","samples":[0],"deps":[],"release_at":360}]}]}"#;
    let r = run("fcfs", LAB, exp);
    let starts: Vec<f64> = r.at("Imager").iter().map(|v| v.start).collect();
    assert_eq!(starts, [360.5, 1800.5, 3240.5]);
    let incubator = r.at("Incubator");
    assert_eq!(incubator.len(), 4, "the retrieval, two waits at home and the return: {incubator:?}");
    assert_eq!(r.results.completed, 1, "one plate, one experiment");
}

/// The wait for a release is the protocol's: it is not a sync wait, and it does not count
/// against execution efficiency (only the stow trips and their transit do).
#[test]
fn the_wait_for_a_release_is_not_overhead() {
    let exp = r#"{"experiments":[{"samples":1,"measure":[],"repeat":{"every":1440,"times":3},
        "steps":[{"kind":"Single/Long","samples":[0],"deps":[],"release_at":360}]}]}"#;
    let r = run("fcfs", LAB, exp);
    let dot = &r.results.experiments[0].path.dots[0];
    assert_eq!(dot.sync_wait, 0.0);
    assert!(dot.planned_wait > 2800.0, "about two days less the work: {}", dot.planned_wait);
    assert!(r.results.execution_efficiency > 90.0, "{}", r.results.execution_efficiency);
}

/// A step released later than its dependencies waits for its release, not for them: the second
/// step of one copy, released 120 minutes after the first, starts at 480.5, not at 390.5.
#[test]
fn a_dependent_step_waits_for_its_own_release() {
    let exp = r#"{"experiments":[{"samples":1,"measure":[],"steps":[
        {"kind":"Single/Long","samples":[0],"deps":[],"release_at":360},
        {"kind":"Single/Long","samples":[0],"deps":[0],"release_at":480}]}]}"#;
    let r = run("fcfs", LAB, exp);
    let starts: Vec<f64> = r.at("Imager").iter().map(|v| v.start).collect();
    assert_eq!(starts, [360.5, 480.5]);
}

/// A release already past when the step becomes ready changes nothing: it starts at once.
#[test]
fn a_past_release_holds_nothing() {
    let exp = r#"{"experiments":[{"samples":1,"measure":[],"submit_time":100,"steps":[
        {"kind":"Single/Long","samples":[0],"deps":[],"release_at":0}]}]}"#;
    let r = run("fcfs", LAB, exp);
    assert_eq!(r.at("Imager")[0].start, 103.5);
}
