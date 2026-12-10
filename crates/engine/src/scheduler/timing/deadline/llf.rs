//! Least Laxity First on the event core (rebuild slice 7a). The old `LLFScheduler` (a label that
//! fell 15 per pass for every flight alike, so the laxity order never changed) is deleted.

use crate::engine::core::ExpView;
use crate::scheduler::inputs::{Input, Need};
use crate::scheduler::{compose, AdmitCtx, Init, PickCtx, Scheduler, Session};
use rand::RngCore;

/// LLF / Least Slack Time (Mok 1983; Dertouzos and Mok, IEEE TSE 15(12), 1989; Liu, *Real-Time
/// Systems*, 2000, sec. 6.3). The laxity of a job at `t` is `deadline - t - remaining`, where
/// `remaining` is the longest chain of work still ahead of the experiment (the engine's
/// `path_remaining`: unfinished steps on the longest dependency chain, the hops between them,
/// the retrieval and the return). The waiting job with the LEAST laxity runs. A served job's
/// remaining work falls, so laxity order CROSSES OVER as work is done: that is what separates
/// LLF from EDF, whose deadline order never changes.
///
/// A MISSING deadline is +infinity laxity: such a job yields to every job that has one. Ties go
/// to the experiment the instrument served last (the incumbent, which damps thrash), then FIFO.
///
/// Stated lab adaptation: the laxity is re-evaluated at each step boundary (when an instrument
/// frees) rather than continuously, and a running step is never interrupted, so preemption
/// happens only between steps. At one instant `now` is common to every candidate and cancels;
/// the crossover comes from the remaining-work decrement alone. Storage admits the experiment
/// with the least laxity the same way. Routing is the neutral default (earliest start).
///
/// A step that states its OWN due time (`due`, else `expires`, issue #40) has its own laxity:
/// that due time less now less its own minutes, the work it is due for.
#[derive(Debug, Clone, Copy, Default)]
pub struct Llf;

impl Scheduler for Llf {
    fn name(&self) -> &'static str {
        "llf"
    }

    fn needs(&self) -> &'static [(Input, Need)] {
        &[(Input::Deadline, Need::Any)]
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(Llf)
    }
}

impl Session for Llf {
    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        compose::keyed_min_sticky(ctx, |e, v, now| v.step_due(e).map_or_else(|| laxity(v, now), |d| d - now - e.minutes))
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        compose::admit_min(ctx, laxity)
    }
}

/// `deadline - now - path_remaining`; infinity without a deadline.
fn laxity(v: &ExpView, now: f64) -> f64 {
    v.deadline.map_or(f64::INFINITY, |d| d - now - v.path_remaining)
}
