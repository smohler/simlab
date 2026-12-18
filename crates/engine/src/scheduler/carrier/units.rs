//! What the carrier rules read of the lab's carriers (`LabState::carriers`, the kinds in
//! `Graph::lab`): which kinds may make a move, the empty leg of the unit the engine would send
//! now, the earliest a unit could be at a place, and when a kind is next at work.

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

/// When `u` is next free: now if it is, at the end of its trip if it travels, when the service at
/// the door where it holds ends if it holds; then no earlier than its kind's next opening.
pub fn free_at(lab: &LabState, u: &CarrierView, pool: &CarrierPool, now: f64) -> f64 {
    let t = match (u.free, u.holding) {
        (true, _) => now,
        (_, true) => now + lab.servers.list[u.at].residual(now),
        _ => u.arrives.unwrap_or(now),
    };
    pool.hours.map_or(t, |h| h.next_open(t))
}

/// The earliest a unit whose kind serves every node of `nodes` can be at `at`: when it is next
/// free, plus its empty leg from where it then stands. `None` when no kind serves them all.
pub fn reach(lab: &LabState, now: f64, nodes: &[NodeId], at: NodeId) -> Option<f64> {
    able(lab, nodes).map(|(u, p)| free_at(lab, u, p, now) + lab.layout.transit(u.at, at)).min_by(f64::total_cmp)
}

/// Can only a person make a move touching `nodes`: some kind serves them all, and no robot kind
/// does? False on a lab without carriers.
pub fn person_only(lab: &LabState, nodes: &[NodeId]) -> bool {
    let able = || pools(lab).iter().filter(|p| serves(lab, p, nodes));
    able().next().is_some() && !able().any(|p| p.kind.name() == "robot")
}

/// When, from `t`, a kind serving every node of `nodes` is next at work (its next opening); `t`
/// itself when one works round the clock or is open then.
pub fn at_work(lab: &LabState, nodes: &[NodeId], t: f64) -> Option<f64> {
    pools(lab).iter().filter(|p| serves(lab, p, nodes)).map(|p| p.hours.map_or(t, |h| h.next_open(t))).min_by(f64::total_cmp)
}
