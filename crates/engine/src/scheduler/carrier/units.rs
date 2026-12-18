//! What the carrier rules read of the lab's carriers (`LabState::carriers`, the kinds in
//! `Graph::lab`): which kinds may make a move, and the empty leg of the unit the engine would send
//! now.

use crate::engine::core::{LabState, NodeId};
use crate::graph::{CarrierPool, STORAGE_TRAITS};
use crate::scheduler::CarrierView;

/// The lab's carrier kinds, in the file's order; none without `[[carrier]]`.
pub fn pools<'a>(lab: &LabState<'a>) -> &'a [CarrierPool] {
    lab.graph.lab.as_ref().map_or(&[], |l| l.carriers.as_slice())
}

/// Is `node` storage (its own robot takes plates in, so no carrier holds at its door)?
pub fn is_storage(lab: &LabState, node: NodeId) -> bool {
    lab.graph.nodes[node].traits == STORAGE_TRAITS
}

/// Does `pool` serve the bench of every node of `nodes`?
pub fn serves(lab: &LabState, pool: &CarrierPool, nodes: &[NodeId]) -> bool {
    nodes.iter().all(|&n| pool.serves(lab.graph.nodes[n].bench))
}

/// The units whose kind serves every node of `nodes`, each with its kind.
fn able<'a>(lab: &'a LabState, nodes: &'a [NodeId]) -> impl Iterator<Item = (&'a CarrierView, &'a CarrierPool)> + 'a {
    let pools = pools(lab);
    lab.carriers.iter().map(move |u| (u, &pools[u.pool])).filter(move |(_, p)| serves(lab, p, nodes))
}

/// The empty leg to `at` of the nearest FREE unit on shift at `now` whose kind serves every node
/// of `nodes` (the unit the engine sends); `None` when no such unit is free.
pub fn nearest_free(lab: &LabState, now: f64, nodes: &[NodeId], at: NodeId) -> Option<f64> {
    let free = able(lab, nodes).filter(|(u, p)| u.free && p.hours.is_none_or(|h| h.is_open(now)));
    free.map(|(u, _)| lab.layout.transit(u.at, at)).min_by(f64::total_cmp)
}
