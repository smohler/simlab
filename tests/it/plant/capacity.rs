//! Issue #44: the most work a lab carries within the stated windows.

use super::LAB;
use simlab::parameters::Parameters;
use simlab::sizing::{capacity, Stop, Week};

/// `n` one-image plates over the week, each due within a day of arriving.
fn file(n: usize) -> String {
    let plate = r#"{"samples":1,"measure":[],"count":N,"due_in":1440,"steps":[{"name":"image","kind":"Single/Long","samples":[0],"deps":[]}]}"#;
    format!(r#"{{"experiments":[{}]}}"#, plate.replace("N", &n.to_string()))
}

/// One 30-minute imager images 48 a day. Work arrives evenly over the 7-day week, each due a day
/// after it arrives, so the last of it may finish on day 8: the lab carries more than 7 x 48 = 336
/// and never more than 8 x 48 = 384. The search ends with its most met load and the least load
/// it measured that was not, one experiment apart.
#[test]
fn the_search_finds_the_edge_within_a_count() {
    let params = Parameters { fail_rate: 0.0, cyclicality: 0.0, ..crate::harness::round_the_clock() };
    let (text, lab) = (file(100), lab_manifest::parse(LAB).unwrap());
    let week = Week { params: &params, experiments: Some(&text), lab: Some(&lab), seed: 1 };
    let found = capacity::search(&week, Stop::OnTime(100.0)).unwrap();
    let most = found.most.expect("some load met the windows").figures.experiments;
    let failed = found.points.iter().filter(|p| p.figures.on_time.iter().any(|w| w.pct < 100.0)).map(|p| p.figures.experiments).min().unwrap();
    assert!((336..=384).contains(&most), "{most}");
    assert_eq!(failed, most + 1, "met {most}, failed at {failed}");
}

/// No window stated: there is nothing to carry "within", and the search says so.
#[test]
fn no_window_no_search() {
    let params = crate::harness::round_the_clock();
    let text = file(10).replace(r#","due_in":1440"#, "").replace(r#""name":"image","#, "");
    let lab = lab_manifest::parse(LAB).unwrap();
    let week = Week { params: &params, experiments: Some(&text), lab: Some(&lab), seed: 1 };
    assert!(capacity::search(&week, Stop::OnTime(95.0)).unwrap_err().contains("says when it is due"));
}
