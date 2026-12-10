//! Rate-Monotonic Scheduling on the event core (rebuild slice 7a). The old `RMSScheduler`
//! (admission by a stand-in period in which one-shot work outranked every real task) is deleted.

use crate::engine::core::{Entry, ExpView};
use crate::scheduler::compose;
use crate::scheduler::inputs::{Input, Need};
use crate::scheduler::keyed::{Dir, Keyed};

/// RMS (Liu and Layland, J.ACM 20(1), 1973; Buttazzo, *Hard Real-Time Computing Systems*,
/// ch. 4): fixed-priority scheduling of PERIODIC tasks, where a task's static priority rises with
/// its rate (shorter period T, higher priority) and every job inherits it. An instrument serves
/// the waiting job whose task has the shortest period, and storage admits the same way. Ties are
/// FIFO (Q2).
///
/// Aperiodic work (a one-shot experiment) has no period; without a server task (Lehoczky, Sha
/// and Strosnider 1987) it is BACKGROUND work, served only when no periodic job waits at that
/// instrument (its key is infinity). With no periodic task at all there is nothing to order and
/// RMS is first come first served; a front end that can refuse says so instead of running
/// (`inputs::check_week`). Stated lab adaptations: an instrument is a processor and preemption
/// happens only between steps. Routing is the neutral default (earliest start).
pub fn rms() -> Keyed {
    Keyed {
        name: "rms",
        pick: |_: &Entry, v: &ExpView, _| period(v),
        admit: |v: &ExpView, _| period(v),
        dir: Dir::Min,
        route: compose::neutral,
        needs: &[(Input::Period, Need::Any)],
    }
}

/// The period of the experiment's task; infinity for aperiodic work.
fn period(v: &ExpView) -> f64 {
    v.task.map_or(f64::INFINITY, |t| t.period)
}
