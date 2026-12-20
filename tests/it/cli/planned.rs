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

/// Insertion repair (`reinserted:<rule>`) runs a day from the CLI, its repairs counted with the
/// plan's figures; one that names no rule is refused by name.
#[test]
fn a_reinserted_rule_runs_a_day_from_the_cli() {
    let out = simlab(&["--day-batch", "--scheduler", "reinserted:srtf"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Completed:       900") && text.contains("Day plan:        planned by srtf"), "{text}");
    let repairs: usize = text.lines().find_map(|l| l.trim().strip_prefix("Repairs:")?.strip_suffix(", by insertion")).expect("the repairs").trim().parse().expect("a count");
    assert!(repairs > 0, "precondition: the default run's failures repaired the plan");
    let bogus = simlab(&["--scheduler", "reinserted:bogus"]);
    assert!(!bogus.status.success());
    assert!(String::from_utf8_lossy(&bogus.stderr).contains("unknown scheduler 'reinserted:bogus'"));
}

/// The non-delay forms run a day from the CLI, through the default run's failures, and differ
/// from the forms that wait for the planned entry; re-planning has no non-delay form.
#[test]
fn a_non_delay_rule_runs_a_day_from_the_cli() {
    for (nondelay, waiting) in [("planned-nd:srtf", "planned:srtf"), ("reinserted-nd:srtf", "reinserted:srtf")] {
        let text = ok(&["--day-batch", "--scheduler", nondelay]);
        assert!(text.contains("Completed:       900") && text.contains("Day plan:        planned by srtf"), "{text}");
        assert_ne!(figures(&text), figures(&ok(&["--day-batch", "--scheduler", waiting])), "{nondelay}");
    }
    assert!(refused(&["--scheduler", "replanned-nd:srtf"]).contains("unknown scheduler 'replanned-nd:srtf'"));
    assert!(refused(&["--scheduler", "planned-nd:bogus"]).contains("unknown scheduler 'planned-nd:bogus'"));
}

// Issue #83: the planner, the objective, the repair and the budget chosen on the command line, a
// day's plan saved and followed, and the plan's figures printed beside what happened.

fn ok(args: &[&str]) -> String {
    let out = simlab(args);
    assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn refused(args: &[&str]) -> String {
    let out = simlab(args);
    assert!(!out.status.success(), "{args:?} ran: {}", String::from_utf8_lossy(&out.stdout));
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// A file of this test's own in the temp directory.
fn scratch(name: &str) -> String {
    std::env::temp_dir().join(format!("simlab-{}-{name}", std::process::id())).display().to_string()
}

/// The output without the line `--save-plan` adds.
fn figures(text: &str) -> String {
    text.lines().filter(|l| !l.starts_with("Plan:")).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_planned_day_prints_its_plan_beside_what_happened() {
    let text = ok(&["--day-batch", "--scheduler", "replanned:srtf"]);
    for said in ["Day plan:        planned by srtf, at the start of the day", "min planned, ", "min happened (mean)", "  Makespan:      "] {
        assert!(text.contains(said), "{said}: {text}");
    }
    let replans: usize = text.lines().find_map(|l| l.trim().strip_prefix("Re-plans:")).expect("the re-plans").trim().parse().expect("a count");
    assert!(replans > 0, "precondition: the default run's failures re-planned the day");
    assert!(!ok(&["--day-batch", "--scheduler", "srtf"]).contains("Day plan:"), "a rule deciding as it goes has no plan");
}

/// A day planned once and saved is followed as the planned rule follows its own: the same run,
/// right-shifted, re-planned or repaired by insertion; and it runs again under other failures,
/// the day unchanged.
#[test]
fn a_saved_plan_is_followed_as_the_planned_rule_follows_its_own() {
    let path = scratch("saved.json");
    for form in ["planned:srtf", "replanned:srtf", "reinserted:srtf", "planned-nd:srtf", "reinserted-nd:srtf"] {
        let own = ok(&["--day-batch", "--scheduler", form]);
        let saved = ok(&["--day-batch", "--scheduler", form, "--save-plan", &path]);
        assert!(saved.contains("entries planned by srtf, written to"), "{saved}");
        let repair = if form != "planned:srtf" { vec!["--scheduler", form] } else { vec![] };
        let followed = ok(&[&["--day-batch", "--follow-plan", &path][..], &repair].concat());
        assert_eq!(figures(&saved), figures(&own), "{form}: saving changed the run");
        assert_eq!(followed, own, "{form}: following the saved plan is not the planned rule's run");
    }
    let params = scratch("calm.json");
    std::fs::write(&params, r#"{"fail_rate": 0.0}"#).expect("a params file");
    assert!(ok(&["-p", &params, "--day-batch", "--follow-plan", &path]).contains("Re-plans:      0"));
    [path, params].iter().for_each(|f| _ = std::fs::remove_file(f));
}

#[test]
fn a_plan_is_saved_and_followed_only_where_it_means_something() {
    let path = scratch("other.json");
    ok(&["--day-batch", "--scheduler", "planned:fcfs", "--save-plan", &path]);
    assert!(refused(&["--day-batch", "--seed", "7", "--follow-plan", &path]).contains("is not a plan of this run's day"));
    assert!(refused(&["--day-batch", "--scheduler", "srtf", "--follow-plan", &path]).contains("may only say how it is repaired"));
    assert!(refused(&["--day-batch", "--seeds", "3", "--follow-plan", &path]).contains("goes with a single local run"));
    assert!(refused(&["--scheduler", "srtf", "--save-plan", &path]).contains("--save-plan saves a planned day"));
    _ = std::fs::remove_file(&path);
}

#[test]
fn the_planners_settings_are_checked_by_name() {
    assert!(refused(&["--plan-objective", "fastest"]).contains("time-to-result"));
    assert!(refused(&["--plan-budget", "0"]).contains("plan_budget = 0"));
    ok(&["--plan-objective", "makespan", "--plan-budget", "3"]);
}

/// A plain build has no CP-SAT: asked for it, by flag or params file, it says so and where to get
/// it, rather than run another rule under its name.
#[cfg(not(feature = "cpsat"))]
#[test]
fn a_plain_build_refuses_cp_sat_by_name() {
    for form in ["planned:cpsat", "replanned:cpsat"] {
        let why = refused(&["--scheduler", form]);
        assert!(why.contains(&format!("unknown scheduler '{form}'")) && why.contains("this build has no CP-SAT planner") && why.contains("just build::cli-cpsat"), "{why}");
    }
    let params = scratch("cpsat.json");
    std::fs::write(&params, r#"{"scheduler_type": "planned:cpsat"}"#).expect("a params file");
    assert!(refused(&["-p", &params]).contains("this build has no CP-SAT planner"));
    _ = std::fs::remove_file(&params);
}

/// With CP-SAT built in (`--features cpsat`, OR-tools installed): a small day planned by it for
/// each objective, right-shifted and re-planned, its plan beside what happened.
#[cfg(feature = "cpsat")]
#[test]
fn cp_sat_plans_a_day_from_the_cli() {
    let params = scratch("small.json");
    std::fs::write(&params, r#"{"total_experiments": 40, "fail_rate": 0.1}"#).expect("a params file");
    for (form, goal) in [("planned:cpsat", "makespan"), ("replanned:cpsat", "time-to-result")] {
        let text = ok(&["-p", &params, "--day-batch", "--scheduler", form, "--plan-objective", goal, "--plan-budget", "0.5"]);
        assert!(text.contains("Completed:       40") && text.contains("planned by cpsat") && text.contains("min planned"), "{form}: {text}");
    }
    _ = std::fs::remove_file(&params);
}
