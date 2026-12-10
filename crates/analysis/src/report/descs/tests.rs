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
    // 29 entries = the 29 names `scheduler::names()` lists. `greedy` and `critical` are
    // load-only aliases of `random` and `heft`, which have their own lines.
    assert_eq!(SCHEDULER_DESCS.len(), 29);
    for name in crate::scheduler::names() {
        assert!(scheduler_desc(name).is_some(), "{name} missing");
    }
    assert!(scheduler_desc("critical").is_none() && scheduler_desc("greedy").is_none());
}
