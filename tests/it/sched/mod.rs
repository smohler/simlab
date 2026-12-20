//! Scheduler behaviour outside the per-rule textbook suites.
//!
//! Rebuild slice 5b retired two suites: `capacityfit.rs` pinned the old storage-entry scan
//! (`capacity::find_earliest_fit`), whose function is gone, a deliberate semantic change
//! (admission is now the event core's live gate, `storagegate.rs`), not a re-record; and
//! `tradeoff.rs`, ignored since slice 4, asserted an ordering across 29 rules at noise level among
//! rules the audit found are not their algorithms (DEFERRED [5b]: deleted rather than restated,
//! since no ordering among them means anything until they are genuine).

#[cfg(feature = "cpsat")]
mod cpsat;
mod dayplan;
mod nondelay;
mod placement;
mod planned;
mod problem;
mod replanned;
mod queues;
mod reinserted;
mod registry;
mod roundrobin;
mod storagegate;
mod timetable;
mod wiring;
