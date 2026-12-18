//! car's storage placement: an experiment's plates go to the storage instrument of the bench with
//! least planned work per instrument, plus [`LACK_MINUTES`] for each step of the experiment whose
//! type the bench lacks. Ties to the lower bench, then the lower node. The work is read at the
//! instant of admission, when every plate of the experiment is placed, so its plates share a bench
//! while that bench's storage has room.

use crate::engine::core::{LabState, NodeId};
use crate::graph::{NodeCapacity, STORAGE_TRAITS};
use crate::scheduler::{Candidate, RouteCtx};

/// Minutes charged for each step of the experiment the bench has no instrument for (tuned).
pub const LACK_MINUTES: f64 = 60.0;

/// The storage instrument, among `ctx.candidates`, whose bench costs least.
pub fn bench(ctx: &RouteCtx) -> NodeId {
    let cost = |c: &Candidate| load(ctx.lab, c.bench, ctx.now) + LACK_MINUTES * lacks(ctx, c.bench) as f64;
    let key = |c: &Candidate| (cost(c), c.bench, c.node);
    ctx.candidates.iter().map(|c| (key(c), c.node)).min_by(|a, b| a.0.0.total_cmp(&b.0.0).then(a.0.1.cmp(&b.0.1)).then(a.0.2.cmp(&b.0.2))).expect("a free slot").1
}

/// The work not yet done at `bench`'s instruments (in service, under repair, queued and on its
/// way there), per instrument; storage and chutes are not instruments here.
fn load(lab: &LabState, bench: usize, now: f64) -> f64 {
    let works = |n: &&NodeId| lab.graph.nodes[**n].traits != STORAGE_TRAITS && lab.graph.nodes[**n].traits.capacity != NodeCapacity::Trash;
    let nodes: Vec<NodeId> = lab.layout.benches[bench].iter().filter(works).copied().collect();
    let work: f64 = nodes.iter().map(|&n| lab.servers.list[n].residual(now) + lab.servers.list[n].pending_minutes()).sum();
    work / nodes.len().max(1) as f64
}

/// The steps of the experiment no instrument on `bench` may serve (its class, and its type if it
/// names one).
fn lacks(ctx: &RouteCtx, bench: usize) -> usize {
    let nodes = &ctx.lab.layout.benches[bench];
    let has = |class, wanted: Option<&str>| nodes.iter().any(|&n| ctx.lab.graph.nodes[n].traits == class && ctx.lab.graph.nodes[n].serves(wanted));
    ctx.exp.plan.steps.iter().filter(|s| !has(s.class, s.instrument_type.as_deref())).count()
}
