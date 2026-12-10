//! Deadline-Monotonic Scheduling on the event core (rebuild slice 7a). The old `DMSScheduler`
//! (storage admission by granted slack, then booking order) is deleted.

use crate::engine::core::{Entry, ExpView};
use crate::scheduler::compose;
use crate::scheduler::inputs::{Input, Need};
use crate::scheduler::keyed::{Dir, Keyed};

/// DMS (Leung and Whitehead, *Performance Evaluation* 2(4), 1982; Audsley, Burns, Richardson
/// and Wellings, 1991): fixed-priority scheduling where a task's STATIC priority is ordered by
/// its RELATIVE deadline D (deadline minus release), shortest first. An instrument serves the
/// waiting job whose task has the smallest D, and storage admits the same way, so a job that has
/// waited long with a large D still loses to a fresh job with a smaller D even when the old job's
/// absolute deadline is earlier: that is where DMS and EDF part. Ties are FIFO (Q2).
///
/// Stated lab adaptations: a one-shot experiment is a single-job task whose D is its own
/// `deadline - submit`; a recurring task's D is one number, the tightest `deadline - release`
/// its jobs declare (a generated stream draws it once and clamps it to its period); an
/// instrument is a processor and preemption happens only between steps. Routing is the neutral
/// default (earliest start). It needs a deadline on every experiment.
pub fn dms() -> Keyed {
    Keyed {
        name: "dms",
        pick: |_: &Entry, v: &ExpView, _| relative_deadline(v),
        admit: |v: &ExpView, _| relative_deadline(v),
        dir: Dir::Min,
        route: compose::neutral,
        needs: &[(Input::Deadline, Need::Every)],
    }
}

/// The static D of the experiment's task; a missing one sorts last.
fn relative_deadline(v: &ExpView) -> f64 {
    let own = || v.deadline.map(|d| d - v.submit);
    v.task.and_then(|t| t.relative_deadline).or_else(own).unwrap_or(f64::INFINITY)
}
