//! Highest Response Ratio Next on the event core (rebuild slice 7b). The old `HRRNScheduler`
//! (the ratio taken at admission on a label, at an "instant" that was not the free instant) is
//! deleted.

use crate::engine::core::{Entry, ExpView};
use crate::scheduler::compose;
use crate::scheduler::keyed::{Dir, Keyed};

/// HRRN (Brinch Hansen, *Operating System Principles*, 1973, sec. 4.3; Stallings, *Operating
/// Systems*, sec. 9.2): whenever an instrument frees at `now`, every waiting job gets the
/// response ratio `R = (w + W) / W`, with `w = now - submit` its wait since SUBMISSION and `W`
/// its total work (`ExpView::work_total`, the service demand), and the greatest `R` is served.
/// Storage admission uses the same ratio at the instant a slot frees. Ties are FIFO (Q2).
///
/// The ratio is re-evaluated at every decision instant: short jobs are favoured, but a long
/// job's ratio grows while it waits, so an old long job overtakes a young short one. The wait
/// runs from submission, not from reaching this instrument, because `R` measures the response
/// the job has already been made to endure. A running step is never interrupted. Routing is the
/// neutral default (earliest start).
pub fn hrrn() -> Keyed {
    Keyed { name: "hrrn", pick: |_: &Entry, v: &ExpView, now| ratio(v, now), admit: ratio, dir: Dir::Max, route: compose::neutral, needs: &[] }
}

/// `(now - submit + work) / work`; 1 for a job of no work (nothing to be favoured for).
fn ratio(v: &ExpView, now: f64) -> f64 {
    if v.work_total <= 0.0 {
        return 1.0;
    }
    ((now - v.submit).max(0.0) + v.work_total) / v.work_total
}
