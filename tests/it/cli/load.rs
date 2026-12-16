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
