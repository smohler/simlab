//! Issue #23: perishable work is skipped, not deferred.

use super::LAB;
use crate::harness::run;

/// Three plates, each imaged once, all released at 60 and each expiring 45 minutes later, on one
/// 30-minute imager.
///
/// Worked by hand: E0 joins at 60.5 and runs 60.5-90.5, E1 runs 90.5-120.5; E2 is still waiting
/// at 105 (60 + 45), so it is skipped there: two images, one expired, and all three experiments
/// finish (E2's plate goes home unimaged).
#[test]
fn a_step_not_started_by_its_expiry_is_skipped() {
    let one = r#"{"samples":1,"measure":[],"steps":[{"kind":"Single/Long","samples":[0],"deps":[],"release_at":60,"expires":45}]}"#;
    let r = run("fcfs", LAB, &format!(r#"{{"experiments":[{one},{one},{one}]}}"#));
    let starts: Vec<f64> = r.at("Imager").iter().map(|v| v.start).collect();
    assert_eq!(starts, [60.5, 90.5]);
    assert_eq!((r.results.expired, r.results.completed), (1, 3));
}

/// 50 plates imaged daily for 20 days on one imager that images 48 a day (1.04 times its
/// capacity). Each day's image expires at the end of its day.
///
/// Worked by hand: every day the imager serves 48 images back to back from 0.5 minutes past
/// the day's release, and the two still waiting expire when the day ends: 2 a day, 40 in all,
/// 960 performed. The queue never carries a day over, so the run ends the day after the last
/// release; without expiry it grows by two a day and the last image is taken ever later.
#[test]
fn an_overloaded_daily_step_misses_a_bounded_share() {
    let plate = r#"{"samples":1,"measure":[],"repeat":{"every":1440,"times":20},
        "steps":[{"kind":"Single/Long","samples":[0],"deps":[],"release_at":0,"expires":1440}]}"#;
    let file = format!(r#"{{"experiments":[{}]}}"#, vec![plate; 50].join(","));
    let r = run("fcfs", LAB, &file);
    assert_eq!(r.results.expired, 40);
    assert_eq!(r.at("Imager").len(), 960);
    assert!(r.results.sim_span < 20.0 * 1440.0 + 60.0, "{}", r.results.sim_span);
}

/// A step that depends on a skipped one is still released: the plate is fed though its image was
/// missed. E1's image expires (as above), and its feed, on the same imager here, runs after.
#[test]
fn a_dependent_of_a_skipped_step_still_runs() {
    let first = r#"{"samples":1,"measure":[],"steps":[{"kind":"Single/Long","samples":[0],"deps":[],"release_at":60}]}"#;
    let second = r#"{"samples":1,"measure":[],"steps":[
        {"kind":"Single/Long","samples":[0],"deps":[],"release_at":60,"expires":10},
        {"kind":"Single/Long","samples":[0],"deps":[0]}]}"#;
    let r = run("fcfs", LAB, &format!(r#"{{"experiments":[{first},{second}]}}"#));
    assert_eq!(r.results.expired, 1);
    assert_eq!(r.order_at("Imager"), [0, 1], "E0's image, then E1's feed");
}
