// Renamed from `basic/greedy.rs` (rebuild slice 1, Q9): the rule was always random routing,
// and "greedy" in scheduling means work-conserving list scheduling. `greedy` stays a
// load-only alias in `registry.rs`. Rebuild slice 5b deleted the old `RandomScheduler` (the
// walk's version, which booked ahead of the clock): the event core runs [`Random`] below.

/// Random routing (Harchol-Balter 2013, ch. 24) on the event core (rebuild slice 5a2): every step
/// that becomes ready goes to a uniformly random UP instrument of its class (`compose::uniform`),
/// drawn from the run's SCHED-salted stream that the engine hands every decision, so the workload
/// never moves with it. Each instrument then serves its own queue FIFO, and admission is FIFO by
/// submission: the rule decides only where, never who. Stateless, so it is its own session.
#[derive(Debug, Clone, Copy, Default)]
pub struct Random;

impl crate::scheduler::Scheduler for Random {
    fn name(&self) -> &'static str {
        "random"
    }

    fn session(&self, _init: &crate::scheduler::Init) -> Box<dyn crate::scheduler::Session> {
        Box::new(Random)
    }
}

impl crate::scheduler::Session for Random {
    fn route(&self, ctx: &crate::scheduler::RouteCtx, rng: &mut dyn rand::RngCore) -> usize {
        crate::scheduler::compose::uniform(ctx, rng)
    }
}
