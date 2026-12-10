//! Length-driven timing schedulers: they rank on how much work a job is (total work, remaining
//! work, DAG depth), not on a due date. Grouped out of the flat `timing/` dir (C7). sjf, ljf, srtf
//! and lrtf run natively on the event core since rebuild slice 7b (sjf and ljf are keys over
//! [`Keyed`](crate::scheduler::keyed::Keyed); srtf and lrtf share one session in `remaining`,
//! because their tie goes to the incumbent); coffman (Coffman-Graham labels over the union of in-system DAGs) is native since slice 10.

mod coffman;
#[cfg(test)]
mod cgtests;
mod futures;
mod ljf;
mod remaining;
mod sjf;

pub use coffman::Coffman;
pub use ljf::ljf;
pub use remaining::{lrtf, srtf};
pub use sjf::sjf;
