// Rebuild slice 9: the old `MultilevelScheduler` (priority's admission with a node score that
// was the same for every candidate) is deleted; the event core runs [`Multilevel`] below.

use super::bands::class_of;
use super::super::inputs::{Input, Need};
use super::super::shares::Turns;
use crate::engine::core::ExpView;
use crate::scheduler::{compose, AdmitCtx, Init, PickCtx, Scheduler, Served, Session};
use rand::RngCore;

/// Multilevel queue scheduling (Silberschatz, Galvin and Gagne, Operating System Concepts 10e,
/// sec. 5.3.5; Tanenbaum, Modern Operating Systems 4e, sec. 2.4.3). Each experiment belongs
/// PERMANENTLY to one class, each class has its own queue and its own discipline, and the classes
/// are served by fixed priority: an instrument takes from class 0 while any class-0 plate waits
/// there, and from class 1 only when class 0 is empty there, and so on. Class 0 is the top
/// queue. Inside class 0 the discipline is round robin with a one-step quantum (a circular
/// FIFO: a plate that just had a turn rejoins behind those already waiting); inside every other
/// class it is FIFO. Storage admits the lowest class waiting, FIFO inside it. A running step is
/// never interrupted.
///
/// The class is the experiment's declared `class` (0 to 2, higher numbers clamp to 2). A file
/// that declares none falls back, and the run says so (`Results.inputs`), to the band of the
/// experiment's `priority`: 8-10 is class 0, 4-7 class 1, 0-3 class 2. A file with neither is
/// refused by name. A generated run draws priorities and bands them. Routing is the neutral
/// default (earliest start).
#[derive(Debug, Clone, Copy, Default)]
pub struct Multilevel;

impl Scheduler for Multilevel {
    fn name(&self) -> &'static str {
        "multilevel"
    }

    fn needs(&self) -> &'static [(Input, Need)] {
        &[(Input::Class, Need::Every)]
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(Queues::default())
    }
}

/// One run: the turn book for the round-robin class.
#[derive(Clone, Debug, Default)]
struct Queues(Turns);

fn class(v: &ExpView) -> u8 {
    class_of(v.class, v.priority)
}

impl Session for Queues {
    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        self.0.pick(ctx.node, ctx.waiting, |e| class(ctx.exps.get(e.exp)), |c| c == 0)
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        compose::admit_min(ctx, |v: &ExpView, _| f64::from(class(v)))
    }

    fn on_complete(&mut self, served: &Served) {
        self.0.record(served);
    }
}
