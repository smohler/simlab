// Rebuild slice 11: the old `LookAheadScheduler` (it never saw the next step: it ranked by
// residual, then by the mean transit to its own class) is deleted; [`lookahead`] scores the
// experiment's next step.

use crate::engine::core::NodeId;
use crate::paths::plan::Plan;
use crate::scheduler::{compose, Candidate, Init, RouteCtx, Scheduler, Session};
use crate::graph::Graph;
use crate::parameters::Parameters;
use rand::RngCore;

/// One-step lookahead placement, in the form of Lookahead-HEFT (Bittencourt, Sakellariou and
/// Madeira, "DAG Scheduling Using a Lookahead Variant of the Heterogeneous Earliest Finish Time
/// Algorithm", PDP 2010): a candidate for the current step is scored by tentatively placing the
/// step's CHILD by earliest finish on top of it, and the candidate with the least such finish
/// wins. Here, for a candidate `c` and each instrument `n` of the next step's class: the plate
/// reaches `n` at `finish_est(c) + transit(c, n)`, `n` is free when its current service and
/// queue end (`c` itself when `n == c`), and the next step ends `minutes(next, n)` later. The
/// score is the least such finish over `n`. With no next step it is plain earliest finish.
///
/// Stated lab adaptation: the child is the FIRST later step that depends on this one (the last
/// processing step looks ahead to measurement), and `n`'s wait is read as it stands now. The
/// literature places the whole DAG ahead of time; here it is live. Ties go to the lowest id; the
/// discipline is FIFO.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lookahead;

impl Scheduler for Lookahead {
    fn name(&self) -> &'static str {
        "lookahead"
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        Box::new(Next { params: init.params.clone() })
    }
}

#[derive(Clone)]
struct Next {
    params: Parameters,
}

impl Session for Next {
    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        let plan: &Plan = &ctx.exp.plan;
        let Some(next) = plan.first_successor(usize::from(ctx.step)) else { return compose::eft(ctx) };
        compose::argmin(ctx.candidates, |c| self.next_finish(ctx, c, next))
    }
}

impl Next {
    /// The least finish of step `next` over the instruments of its class, if it follows `c`.
    fn next_finish(&self, ctx: &RouteCtx, c: &Candidate, next: usize) -> f64 {
        let (graph, plan): (&Graph, &Plan) = (ctx.lab.graph, &ctx.exp.plan);
        // The experiment is under way by its next step, which starts in that instrument's hours for
        // it: none on one that keeps the lab's (the automation runs on), else its own (`NodeOps`).
        let lab_hours = ctx.lab.layout.hours;
        let wanted = plan.steps[next].instrument_type.as_deref();
        ctx.lab.layout.class(plan.steps[next].class).iter().filter(|&&n| graph.nodes[n].serves(wanted)).map(|&n| {
            let (server, hours) = (&ctx.lab.servers.list[n], graph.nodes[n].ops.start_hours(lab_hours, true));
            let free = if n == c.node { c.finish_est } else { hours.next_open(ctx.now + server.residual(ctx.now)) + server.pending_minutes() };
            let arrive = c.finish_est + ctx.lab.layout.transit(c.node, n);
            hours.next_open(arrive.max(free)) + plan.minutes_on(next, n, graph, &self.params)
        }).fold(f64::INFINITY, f64::min)
    }
}
