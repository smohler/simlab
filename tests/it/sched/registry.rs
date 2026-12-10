//! The scheduler registry against the benchmark harness's list of rules.
//!
//! Moved from `src/sim/scheduler/registrytests.rs` (crates phase 1, behaviour-preserving): it names
//! `benchmark::ALL_SCHEDULERS`, a layer above the scheduler. The tables themselves are private to
//! the registry; `scheduler::names()` is generated from exactly those four tables, so the set it
//! returns IS the tables' names (`every_name_is_reachable_exactly_once` pins that in the registry).

use simlab::scheduler::names;

fn table_names() -> std::collections::BTreeSet<&'static str> {
    names().into_iter().collect()
}

/// `greedy` used to be reachable ONLY through `from_name`'s
/// `unwrap_or_else` fallback, so a typo'd bench row printed its own label
/// while running greedy. The tables and `ALL_SCHEDULERS` must agree as sets,
/// or the benchmark harness is silently mislabelling a scheduler.
#[test]
fn the_registry_tables_and_all_schedulers_agree_as_sets() {
    let benched: std::collections::BTreeSet<&str> =
        simlab::benchmark::ALL_SCHEDULERS.iter().copied().collect();
    assert_eq!(table_names(), benched);
}
