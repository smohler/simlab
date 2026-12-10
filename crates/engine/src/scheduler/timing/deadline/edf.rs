//! Earliest Deadline First on the event core (rebuild slice 7a). The old `EDFScheduler` (storage
//! admission by deadline, then booking order at every instrument) is deleted.

use crate::engine::core::{Entry, ExpView};
use crate::scheduler::compose;
use crate::scheduler::inputs::{Input, Need};
use crate::scheduler::keyed::{Dir, Keyed};

/// EDF (Liu and Layland, J.ACM 20(1), 1973; the non-preemptive variant of Jeffay, Stanat and
/// Martel, RTSS 1991; Buttazzo, *Hard Real-Time Computing Systems*, ch. 3-4): whenever an
/// instrument frees, it serves the waiting job with the earliest ABSOLUTE deadline, and when
/// storage has room it admits the experiment with the earliest deadline. Ties are FIFO (Q2).
///
/// Stated lab adaptation: an instrument is a processor, a step is the unit of work, and
/// preemption happens only between steps; a running step is never interrupted. EDF says nothing
/// about which instrument a job joins, so routing is the neutral default (earliest start).
/// It needs a deadline on every experiment (`inputs::reads`): a file without one is refused by
/// name, a generated run draws them. A step that states its OWN due time (`due`, else
/// `expires`) is ranked on that rather than on its experiment's (issue #40): a long-lived
/// experiment has one deadline for weeks while each of its steps is due on its own day. Such
/// steps satisfy the need for a deadline.
pub fn edf() -> Keyed {
    Keyed {
        name: "edf",
        pick: |e: &Entry, v: &ExpView, _| v.step_due(e).unwrap_or_else(|| due(v)),
        admit: |v: &ExpView, _| due(v),
        dir: Dir::Min,
        route: compose::neutral,
        needs: &[(Input::Deadline, Need::Every)],
    }
}

/// The experiment's absolute deadline; a missing one sorts last (`edf` refuses a file that has
/// none, so this is reached only by a caller that skipped the check).
fn due(v: &ExpView) -> f64 {
    v.deadline.unwrap_or(f64::INFINITY)
}
