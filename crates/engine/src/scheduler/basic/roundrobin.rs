// Rebuild slice 6: the old `RoundRobinScheduler` (cyclic instrument choice with no time slice,
// which is round-robin TASK ASSIGNMENT, not round-robin scheduling) is deleted; the event core
// runs [`RoundRobin`] below.

use super::super::shares::Turns;
use crate::scheduler::{Init, PickCtx, Scheduler, Served, Session};
use rand::RngCore;

/// Round-robin time slicing (Silberschatz, Galvin and Gagne, sec. 5.3.3; Tanenbaum, sec. 2.4.3),
/// with the quantum fixed at ONE STEP and preemption only between steps (a running step is never
/// interrupted). Each instrument's ready queue is a circular FIFO: a job that finishes a step
/// rejoins at the TAIL, behind every job already queued, and the head runs next. The tail time of
/// an experiment's waiting entry is the later of when it joined this queue and when this
/// instrument last finished a step of that experiment, so an experiment with several plates
/// waiting here takes one step per turn rather than all its plates in a row. Ties go FIFO by entry
/// id. When every experiment has one plate and one step here, no entry is held back, so the rule is
/// exactly fcfs; the two differ only for multi-step or multi-plate experiments.
///
/// Routing is the stated neutral default (earliest start); admission is FIFO. State: when each
/// instrument last finished a step of each experiment (moved only in `on_complete`).
#[derive(Debug, Clone, Copy, Default)]
pub struct RoundRobin;

impl Scheduler for RoundRobin {
    fn name(&self) -> &'static str {
        "roundrobin"
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(Rotation::default())
    }
}

/// One run: the turn book (`scheduler/shares.rs`).
#[derive(Clone, Debug, Default)]
struct Rotation(Turns);

impl Session for Rotation {
    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        self.0.pick(ctx.node, ctx.waiting, |_| 0, |_| true)
    }

    fn on_complete(&mut self, served: &Served) {
        self.0.record(served);
    }
}
