//! `--load` and `--load --until` at the command line: what each row says it measured.

use super::sizing::{ok, scratch, WEEK};

/// A counted entry's arrivals are drawn over the run's duration (`sim_duration`), so with 20 160
/// minutes the window is 20 160 / 1 440 = 14.0 days, not a week: the column, the search's
/// sentence and the JSON say so. At the default 10 080 minutes the column still reads "a week".
#[test]
fn load_names_the_window_its_arrivals_were_drawn_over() {
    let week = scratch("window.json", WEEK);
    let due = scratch("window-due.json", &WEEK.replace(r#""count":40,"#, r#""count":40,"due_in":1440,"#));
    let two = scratch("window-params.json", r#"{"sim_duration":20160}"#);
    let table = ok(&["--load", "--experiments", &week, "-p", &two]);
    assert!(!table.contains("a week") && table.lines().next().unwrap().contains("in 14.0 days"), "{table}");
    let search = ok(&["--load", "--until", "on-time", "--experiments", &due, "-p", &two]);
    assert!(!search.contains("a week") && search.contains("in 14.0 days"), "{search}");
    for (args, key) in [(vec!["--load"], "loads"), (vec!["--load", "--until", "on-time"], "capacity")] {
        let json: serde_json::Value = serde_json::from_str(&ok(&[&args[..], &["--experiments", &due, "-p", &two, "--output", "json"]].concat())).unwrap();
        assert_eq!((json["window_minutes"].as_f64(), json[key].is_null()), (Some(20160.0), false), "{json}");
    }
    assert!(ok(&["--load", "--experiments", &week]).lines().next().unwrap().contains("a week"));
}

/// Each row of `--load` and of `--load --until` carries its busiest type and the types it was
/// short of, in the table and in the JSON (what they name is worked out by hand in the sizing
/// unit tests; here, that every row says them).
#[test]
fn every_load_row_names_its_busiest_and_short_types() {
    let due = scratch("types-due.json", &WEEK.replace(r#""count":40,"#, r#""count":40,"due_in":1440,"#));
    for args in [vec!["--load"], vec!["--load", "--until", "on-time"]] {
        let table = ok(&[&args[..], &["--experiments", &due]].concat());
        let head = table.lines().next().unwrap();
        assert!(head.contains("busiest") && head.contains("short"), "{table}");
        let json: serde_json::Value = serde_json::from_str(&ok(&[&args[..], &["--experiments", &due, "--output", "json"]].concat())).unwrap();
        let points = json["loads"].as_array().or(json["capacity"]["points"].as_array()).unwrap().clone();
        assert!(points.iter().all(|p| p["busiest"]["busy_pct"].as_f64().is_some_and(|b| (0.0..=100.0).contains(&b)) && p["short"].is_array()), "{json}");
    }
}
