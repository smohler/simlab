//! The one integration-test target. It replaces 59 (`tests/*.rs` + `tests/*/main.rs`):
//! cargo links one binary per target, so 59 targets meant 59 links against `simlab`
//! and 59 copies of its test-profile code on disk. Each former target is now a module,
//! grouped by area. Run one area with a filter: `cargo test --test it sched::`.
//!
//! `cloud::` holds the suites that read the `cloud` feature; each gates its own
//! cloud-only items with `#[cfg(feature = "cloud")]`, so a default build compiles and
//! runs the rest. `harness/` runs a declared lab on a declared experiment file through the
//! full engine; `textbook::` is built on it. `plant::` holds the long-lived-work features
//! (release, expiry, hours, setup, operators, zones, derived work), each hand-worked.

mod cli;
mod cloud;
mod demand;
mod harness;
mod metrics;
mod plant;
mod release;
mod sched;
mod textbook;
