// Rebuild slice 11: the old `BenchAwareScheduler` (picks per bench, held twice, times an absolute
// free-at timestamp) is deleted; [`benchaware`] reads the minutes outstanding on each bench.

use crate::scheduler::{compose, RouteCtx, Routed};
use crate::engine::core::NodeId;

/// The weight of a bench's load per instrument against the finish estimate: minutes for minutes.
pub const BETA: f64 = 1.0;

/// benchaware, a simlab heuristic with no published algorithm (the nearest literature is
/// join-the-least-loaded server group, with load as outstanding work). A ready step goes to the
/// instrument of least `finish_est + BETA x outstanding / size`, where `finish_est` is its
/// earliest finish there (transit, the work queued, this instrument's own minutes), `outstanding`
/// is the minutes of work not yet done on the candidate's bench (what is in service, under
/// repair, queued and travelling there, at this moment) and `size` is how many instruments the
/// bench has. Both count only the bench's instruments that can SERVE the step (its class, and its
/// type where it names one), the ones it competes for: the storage robot and everything else is
/// not part of this step's load. So a
/// bench is not "overloaded" for having more instruments or for storage traffic, and among
/// equivalent instruments the less loaded bench wins. Every term is in minutes relative to now, so the
/// choice does not depend on the time of week. `BETA` is 1 (a fixed constant). Ties go to the
/// lowest id; the discipline is FIFO.
pub fn benchaware() -> Routed {
    Routed { name: "benchaware", route: place }
}

fn place(ctx: &RouteCtx) -> NodeId {
    compose::argmin(ctx.candidates, |c| c.finish_est + BETA * per_instrument(ctx, c.node))
}

/// The minutes outstanding per instrument on `node`'s bench, over the instruments that can serve the step.
fn per_instrument(ctx: &RouteCtx, node: NodeId) -> f64 {
    let (minutes, peers) = ctx.lab.peer_load(node, ctx.wanted(), ctx.now);
    minutes / peers.max(1) as f64
}
