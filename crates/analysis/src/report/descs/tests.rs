use super::*;

#[test]
fn every_registered_scheduler_name_has_a_description() {
    for (name, _) in SCHEDULER_DESCS {
        assert!(scheduler_desc(name).is_some(), "{name} lost its description");
    }
}

#[test]
fn the_table_has_no_duplicate_or_empty_entries() {
    let mut names: Vec<&str> = SCHEDULER_DESCS.iter().map(|(n, _)| *n).collect();
    let total = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), total, "duplicate scheduler name in the table");
    assert!(SCHEDULER_DESCS.iter().all(|(_, d)| !d.is_empty()));
}

#[test]
fn an_unknown_name_has_no_description() {
    assert_eq!(scheduler_desc("nosuchscheduler"), None);
}

#[test]
fn descriptions_cover_every_registry_name_and_no_alias() {
    // 35 entries = the 35 names `scheduler::names()` lists. `greedy` and `critical` are
    // load-only aliases of `random` and `heft`, which have their own lines.
    assert_eq!(SCHEDULER_DESCS.len(), 35, "34 rules and mixed (#148)");
    for name in crate::scheduler::names() {
        assert!(scheduler_desc(name).is_some(), "{name} missing");
    }
    assert!(scheduler_desc("critical").is_none() && scheduler_desc("greedy").is_none());
}

#[test]
fn a_planned_rule_is_described_as_followed_and_an_unknown_one_is_not() {
    assert!(scheduler_desc("planned:srtf").is_some_and(|d| d.contains("right-shift")));
    assert_eq!(scheduler_desc("planned:nosuchscheduler"), None);
}

#[test]
fn a_replanned_rule_is_described_as_planned_again_and_an_unknown_one_is_not() {
    assert!(scheduler_desc("replanned:srtf").is_some_and(|d| d.contains("planned again")));
    assert_eq!(scheduler_desc("replanned:nosuchscheduler"), None);
}

/// CP-SAT's two forms say what the solver is given and what it leaves out, in every build.
#[test]
fn the_cp_sat_forms_are_described_and_say_what_the_problem_leaves_out() {
    assert!(scheduler_desc("planned:cpsat").is_some_and(|d| d.contains("CP-SAT") && d.contains("right-shift") && d.contains("staffed hours")));
    assert!(scheduler_desc("replanned:cpsat").is_some_and(|d| d.contains("planned again by CP-SAT")));
    assert_eq!(scheduler_desc("cpsat"), None);
}

#[test]
fn a_reinserted_rule_is_described_as_insertion_repair_and_an_unknown_one_is_not() {
    assert!(scheduler_desc("reinserted:srtf").is_some_and(|d| d.contains("repaired by insertion") && d.contains("Nothing else in the plan moves")));
    assert!(scheduler_desc("reinserted:cpsat").is_some_and(|d| d.contains("CP-SAT") && d.contains("repaired by insertion")));
    assert_eq!(scheduler_desc("reinserted:nosuchscheduler"), None);
}

/// Both non-delay forms are described as such, for a rule's plan and CP-SAT's; a name with no
/// planner after it, or a non-delay re-plan, is not.
#[test]
fn the_non_delay_forms_are_described_as_never_idle_with_a_plate_waiting() {
    for name in ["planned-nd:srtf", "reinserted-nd:ldr", "planned-nd:cpsat", "reinserted-nd:cpsat"] {
        assert!(scheduler_desc(name).is_some_and(|d| d.contains("non-delay") && d.contains("idle while a plate waits")), "{name}");
    }
    assert!(scheduler_desc("reinserted-nd:srtf").is_some_and(|d| d.contains("repaired by insertion")));
    for name in ["planned-nd:nosuch", "replanned-nd:srtf", "planned-nd:"] {
        assert_eq!(scheduler_desc(name), None, "{name}");
    }
}
