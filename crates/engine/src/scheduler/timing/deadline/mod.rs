//! Deadline-driven timing schedulers: they rank on a due date (or the laxity derived from it) or
//! on a task's period, not on job length. Grouped out of the flat `timing/` dir (C7). All four
//! run natively on the event core since rebuild slice 7a (`edf`, `dms` and `rms` are keys over
//! [`Keyed`](crate::scheduler::keyed::Keyed); `llf` has its own session for the incumbent tie).

mod dms;
mod edf;
mod llf;
mod rms;

pub use dms::dms;
pub use edf::edf;
pub use llf::Llf;
pub use rms::rms;
