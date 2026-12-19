//! `--scheduler planned:<rule>` (issue #78): the day planned with the rule, then followed through
//! the default run's failures; `replanned:<rule>` (issue #81) plans the rest of the day again at
//! each failure. Each runs from the CLI like any rule; one that names no rule is refused by name.

use std::process::{Command, Output};

fn simlab(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_simlab")).args(args).output().expect("simlab runs")
}

#[test]
fn a_planned_rule_runs_a_day_from_the_cli() {
    let out = simlab(&["--day-batch", "--scheduler", "planned:srtf"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Completed:       900") && text.contains("Makespan:"), "{text}");
}

#[test]
fn a_planned_rule_of_no_rule_is_refused_by_name() {
    let out = simlab(&["--scheduler", "planned:bogus"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown scheduler 'planned:bogus'"));
}

#[test]
fn a_replanned_rule_runs_a_day_from_the_cli() {
    let out = simlab(&["--day-batch", "--scheduler", "replanned:srtf"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Completed:       900") && text.contains("Makespan:"), "{text}");
}

#[test]
fn a_replanned_rule_of_no_rule_is_refused_by_name() {
    let out = simlab(&["--scheduler", "replanned:bogus"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown scheduler 'replanned:bogus'"));
}
