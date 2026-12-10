//! Textbook tests for the job-length rules (sjf, ljf, hrrn, coffman) and the preemptive
//! remaining-work rules (srtf, lrtf, llf), each through the full engine.
//!
//! Every scenario runs on [`LAB`]: one storage hotel, ONE Single/Long incubator `Inc` and
//! two identical Multi/Short handlers `LiqA`/`LiqB`, with zero transit. Facts the arithmetic
//! in every doc comment uses (each checked in today's timetables):
//! - retrieval is `STAGING_TIME` 2 + the hotel's 2 = 4 min, and the hotel serves one plate
//!   at a time, so experiments submitted together become ready 4 min apart;
//! - the measurement is a Single/Long visit, and `Inc` is the only Single/Long instrument,
//!   so every measurement lands on `Inc` (never a random pick, P9) and takes `Inc`'s own
//!   1 min. Declared steps are all >= 6 min, so [`steps_at`] tells them apart by length;
//! - the return to storage is the hotel's 2 min.
//!
//! Decisions assumed (BRIEF): Q1 per-instrument queues ordered by the rule; Q2 FIFO by
//! arrival at the instrument's queue as every tie-break; preemption only between steps.
//! Q3 (consecutive same-instrument steps pass through storage) is honoured by reading step
//! boundaries off the timetable rather than hard-coding them. Q5/Q6 (what counts as work,
//! and its granularity) are left open: every scenario keeps its margins wide enough that
//! total work, imminent step and remaining work, with or without the fixed stages, agree.
//! Q7: `LiqA`/`LiqB` serve one plate group at a time today; the tests that use them check
//! that as a precondition.

use crate::harness::{Run, run_with};
use simlab::report::schedule::Row;

mod coffman;
mod hrrn;
mod ljf;
mod llf;
mod lrtf;
mod sjf;
mod srtf;

/// One hotel, one incubator (which also measures, in 1 min), two identical handlers.
/// The bin is never visited; a lab without one is refused.
pub const LAB: &str = r#"
[lab]
name = "one incubator, twin handlers"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "A"
instruments = [
  { name = "Hotel", capacity = "single", duration = "short", processing_time = 2.0 },
  { name = "Inc",   capacity = "single", duration = "long",  processing_time = 1.0 },
  { name = "LiqA",  capacity = "multi",  duration = "short", processing_time = 10.0 },
  { name = "LiqB",  capacity = "multi",  duration = "short", processing_time = 10.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// `Inc`'s own time, i.e. a measurement's length.
pub const MEASURE: f64 = 1.0;

/// `rule` on [`LAB`] with `experiments`, at a given storage capacity.
pub fn run_cap(rule: &str, experiments: Vec<serde_json::Value>, cap: usize) -> Run {
    let text = crate::harness::file(experiments);
    run_with(rule, LAB, &text, crate::harness::SEED, |p, _| p.storage_capacity = cap)
}

/// `rule` on [`LAB`] with storage large enough (50, the default) to keep admission out.
pub fn run(rule: &str, experiments: Vec<serde_json::Value>) -> Run {
    run_cap(rule, experiments, 50)
}

/// `experiment` with an absolute deadline.
pub fn deadline(mut experiment: serde_json::Value, at: f64) -> serde_json::Value {
    experiment["deadline"] = at.into();
    experiment
}

/// Every visit to `name`, in start order; empty if the instrument was never used (unlike
/// `Run::at`, which panics, since an unused twin is a finding here, not a setup error).
pub fn visits<'a>(r: &'a Run, name: &str) -> Vec<&'a Row> {
    let mut v: Vec<&Row> = r.rows.iter().filter(|x| x.instrument.as_deref() == Some(name)).collect();
    v.sort_by(|a, b| a.start.total_cmp(&b.start));
    v
}

/// Declared steps (not measurements) on `name`, in start order.
pub fn steps_at<'a>(r: &'a Run, name: &str) -> Vec<&'a Row> {
    visits(r, name).into_iter().filter(|v| v.end - v.start > MEASURE + 0.5).collect()
}

/// Experiment ids in the order their declared steps started on `name`.
pub fn step_order(r: &Run, name: &str) -> Vec<usize> {
    steps_at(r, name).iter().map(|v| v.experiment_id).collect()
}

/// `experiment`'s first declared step on `name`.
pub fn step<'a>(r: &'a Run, name: &str, experiment: usize) -> &'a Row {
    let found = steps_at(r, name).into_iter().find(|v| v.experiment_id == experiment);
    found.unwrap_or_else(|| panic!("E{experiment} has no declared step on {name}"))
}

/// When `experiment`'s liquid step (on either handler) ended.
pub fn liquid_end(r: &Run, experiment: usize) -> f64 {
    let on_liq = |v: &&Row| v.instrument.as_deref().is_some_and(|n| n.starts_with("Liq"));
    r.of(experiment).into_iter().find(on_liq).unwrap_or_else(|| panic!("E{experiment} has no liquid step")).end
}

/// Whether `name` is occupied by some visit at instant `t`.
pub fn busy_at(r: &Run, name: &str, t: f64) -> bool {
    visits(r, name).iter().any(|v| v.start <= t && t < v.end)
}

/// Q7 precondition: no two visits on `name` overlap (it serves one plate group at a time).
pub fn assert_serial(r: &Run, name: &str) {
    let v = visits(r, name);
    let clash = v.windows(2).find(|w| w[1].start < w[0].end - 1e-9);
    assert!(clash.is_none(), "precondition: {name} hosted two experiments at once: {clash:?}");
}

/// Precondition: every experiment in `waiting` reached `name` for a declared step no later
/// than `t`, i.e. it is in the queue when the instrument frees at `t`.
pub fn assert_waiting(r: &Run, name: &str, waiting: &[usize], t: f64) {
    for &e in waiting {
        let v = step(r, name, e);
        assert!(v.arrive <= t, "precondition: E{e} reached {name} at {} > the free instant {t}", v.arrive);
    }
}
