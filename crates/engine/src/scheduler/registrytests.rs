//! `registry.rs`'s unit tests, moved out verbatim when the alias table took the file past
//! the length limit (rebuild slice 1).

use super::*;

const TABLES: [SchedulerTable; 4] = [
    BASIC_SCHEDULERS,
    PRIORITY_SCHEDULERS,
    TIMING_AWARE_SCHEDULERS,
    ADVANCED_SCHEDULERS,
];

fn table_names() -> std::collections::BTreeSet<&'static str> {
    TABLES.iter().flat_map(|t| t.iter()).map(|(n, _)| *n).collect()
}

/// `names()` is what `--scheduler` prints on a bad value, so it must be the 35
/// table entries exactly once, and each must resolve by name.
#[test]
fn every_name_is_reachable_exactly_once() {
    assert_eq!(names().len(), 35, "34 rules and mixed (#148)");
    assert_eq!(names().iter().copied().collect::<std::collections::BTreeSet<_>>(), table_names());
    for name in names() {
        try_from_name(name).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

/// Q9: the aliases still load, each with a note, and neither is a listed name.
#[test]
fn the_aliases_load_with_a_note_and_are_not_names() {
    for alias in ["greedy", "critical"] {
        assert!(try_from_name(alias).is_ok(), "{alias} must still load");
        assert!(ALIASES.iter().any(|(a, ..)| *a == alias), "{alias} must say what it runs");
        assert!(!names().contains(&alias), "{alias} must not be offered");
    }
    assert!(names().contains(&"random") && names().contains(&"heft"));
    assert_eq!(try_from_name("critical").expect("loads").name(), "heft", "critical is merged into heft (slice 10)");
    assert_eq!(try_from_name("greedy").expect("loads").name(), "random");
}

/// The toggle's whole point: a typo must be an error, not another rule in disguise.
#[test]
fn try_from_name_rejects_an_unknown_name_and_names_the_valid_set() {
    let Err(e) = try_from_name("nosuchscheduler") else { panic!("must not fall back") };
    assert!(e.contains("nosuchscheduler") && e.contains("benchaware"), "{e}");
}
