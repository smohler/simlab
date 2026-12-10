//! srtf and lrtf on the event core (rebuild slice 7b): the two rules that rank on the work a job
//! has LEFT. The old `SRTFScheduler`/`LRTFScheduler` (a label lowered by a constant 15 per
//! engine pass, whatever the pass did) are deleted.

use crate::engine::core::ExpView;
use crate::scheduler::{compose, AdmitCtx, Init, PickCtx, Scheduler, Session};
use rand::RngCore;

/// SRTF / SRPT (Schrage, "A proof of the optimality of the shortest remaining processing time
/// discipline", Operations Research 16(3), 1968) and its mirror LRTF. Whenever an instrument
/// frees, it serves the waiting job with the LEAST (srtf) or GREATEST (lrtf) REMAINING work
/// (`ExpView::work_remaining`: the planned instrument-minutes not yet served, which falls by a
/// stage's planned minutes as each completes, `paths::work`). Ties go to the experiment the
/// instrument served last (the incumbent, which damps thrash between two equal jobs), then FIFO.
/// Storage admits by total work (a job not yet admitted has done none, so its remaining IS its
/// total): the least for srtf, the greatest for lrtf.
///
/// Stated lab adaptation: a running step is never interrupted, so a job is preempted only at a
/// step boundary, when its next step queues behind a job with less (srtf) or more (lrtf) work
/// left. Remaining work is re-read at each decision. Routing is the neutral default (earliest
/// start).
#[derive(Debug, Clone, Copy)]
pub struct Remaining {
    name: &'static str,
    least: bool,
}

pub fn srtf() -> Remaining {
    Remaining { name: "srtf", least: true }
}

pub fn lrtf() -> Remaining {
    Remaining { name: "lrtf", least: false }
}

impl Scheduler for Remaining {
    fn name(&self) -> &'static str {
        self.name
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(*self)
    }
}

impl Session for Remaining {
    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        let sign = if self.least { 1.0 } else { -1.0 };
        compose::keyed_min_sticky(ctx, |_, v, _| sign * left(v))
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        if self.least { compose::admit_min(ctx, |v, _| left(v)) } else { compose::admit_max(ctx, |v, _| left(v)) }
    }
}

fn left(v: &ExpView) -> f64 {
    v.work_remaining
}
