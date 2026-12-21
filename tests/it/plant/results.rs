//! Issue #31: results per named step, and per experiment name across entries.

use super::LAB;
use crate::harness::run;

/// Three plates named "plate", each with one step named "image": released at 60, expiring 45
/// later and due 40 after its release, on one 30-minute imager.
///
/// Worked by hand: E0 runs 60.5-90.5 (due by 100: on time), E1 runs 90.5-120.5 (20.5 late), E2
/// expires at 105. The "image" row: 3 visits, 2 done, 1 expired, a mean wait of
/// (0.5 + 30.5) / 2 = 15.5 from the release, one late finish, worst by 20.5. The three entries
/// share a name, so they are one experiment row of 3.
#[test]
fn a_named_step_has_one_row_across_experiments() {
    let one = r#"{"name":"plate","samples":1,"measure":[],"steps":[{"name":"image","kind":"Single/Long","samples":[0],"deps":[],"release_at":60,"expires":45,"due":40}]}"#;
    let r = run("fcfs", LAB, &format!(r#"{{"experiments":[{one},{one},{one}]}}"#));
    let s = &r.results.by_step;
    assert_eq!(s.len(), 1);
    assert_eq!((s[0].name.as_str(), s[0].visits, s[0].done, s[0].expired, s[0].late_finishes), ("image", 3, 2, 1, 1));
    assert_eq!((s[0].avg_wait, s[0].worst_lateness), (15.5, 20.5));
    let e = &r.results.by_experiment;
    assert_eq!((e.len(), e[0].name.as_str(), e[0].experiments), (1, "plate", 3));
}

/// A repeated step keeps its name in every copy: 2 plates x 3 days of "image" is one row of 6.
#[test]
fn a_repeated_step_is_one_row() {
    let plate = r#"{"samples":1,"measure":[],"repeat":{"every":1440,"times":3},
        "steps":[{"name":"image","kind":"Single/Long","samples":[0],"deps":[],"release_at":0}]}"#;
    let r = run("fcfs", LAB, &format!(r#"{{"experiments":[{plate},{plate}]}}"#));
    let s = &r.results.by_step;
    assert_eq!((s.len(), s[0].visits, s[0].done), (1, 6, 6));
}
