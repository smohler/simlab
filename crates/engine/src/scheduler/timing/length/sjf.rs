//! Shortest Job First on the event core (rebuild slice 7b). The old `SJFScheduler` (admission
//! ordered by a random `service_time` label or the `samples x steps` proxy, then booking order at
//! the instrument) is deleted.

use crate::engine::core::{Entry, ExpView};
use crate::scheduler::compose;
use crate::scheduler::keyed::{Dir, Keyed};

/// SJF / Shortest Process Next (Smith 1956, the SPT rule; Conway, Maxwell and Miller, *Theory of
/// Scheduling*, 1967; Silberschatz, Galvin and Gagne, *Operating System Concepts*, sec. 5.3.2).
/// Whenever an instrument frees, it serves the waiting job with the least TOTAL WORK
/// (`ExpView::work_total`: the instrument-minutes of the experiment's whole plan, `paths::work`),
/// and when storage has room it admits the experiment with the least total work. Only jobs
/// present at that instant compete, and a running step is never interrupted. Ties are FIFO (Q2).
///
/// The job's length is fixed at arrival: it does not fall as the job is served (that is srtf's
/// remaining work). Routing is the neutral default (earliest start). The work is the plan's own
/// minutes, so no external input is needed.
pub fn sjf() -> Keyed {
    Keyed { name: "sjf", pick: |_: &Entry, v: &ExpView, _| v.work_total, admit: |v: &ExpView, _| v.work_total, dir: Dir::Min, route: compose::neutral, needs: &[] }
}
