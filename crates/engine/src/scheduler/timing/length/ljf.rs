//! Longest Job First on the event core (rebuild slice 7b). The old `LJFScheduler` (which routed
//! every step to the busiest instrument and ranked a step-count proxy at admission) is deleted.

use crate::engine::core::{Entry, ExpView};
use crate::scheduler::compose;
use crate::scheduler::keyed::{Dir, Keyed};

/// LJF, the mirror of SJF (Pinedo, *Scheduling*, on the LPT rule): whenever an instrument frees,
/// it serves the waiting job with the GREATEST total work (`ExpView::work_total`), and storage
/// admits the experiment with the greatest total work. Ties are FIFO (Q2). A running step is
/// never interrupted.
///
/// Routing is the neutral default, earliest start, so a step goes to whichever instrument of its
/// class is available first; with the longest job served first at each instrument this is
/// Longest Processing Time list scheduling (Graham 1969), which balances the instruments. LJF
/// is a deliberately poor rule for mean flow time (it is SPT's worst case), and says so.
pub fn ljf() -> Keyed {
    Keyed { name: "ljf", pick: |_: &Entry, v: &ExpView, _| v.work_total, admit: |v: &ExpView, _| v.work_total, dir: Dir::Max, route: compose::neutral, needs: &[] }
}
