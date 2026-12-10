//! Bench layout: how many of each instrument type a bench gets, and what a
//! traversal between two nodes costs.

use super::{MEASUREMENT_TRAITS, Node, NodeTraits, STORAGE_TRAITS, TRASH_TRAITS};
use crate::parameters::Parameters;

/// The two types a plan cannot do without: every plate retrieves and returns at
/// `STORAGE_TRAITS` and measures at `MEASUREMENT_TRAITS` (`paths/plan.rs`). Trash is
/// genuinely optional — `plan.rs` tests for it before adding the stage — and so are
/// both Multi bins, which a plan weights by `Parameters::class_mix` whatever the graph holds.
const ESSENTIAL: [NodeTraits; 2] = [STORAGE_TRAITS, MEASUREMENT_TRAITS];

pub(super) fn simple_nodes(params: &Parameters) -> Vec<Node> {
    let node_types = params.node_types();
    node_types
        .iter()
        .enumerate()
        .map(|(id, &traits)| Node::new(id, 0, traits))
        .collect()
}

/// Assign traits based on dist_balance and node_type_ratios.
pub(super) fn assign_traits(
    pos: usize,
    params: &Parameters,
    bench: usize,
    node_types: &[NodeTraits],
) -> NodeTraits {
    let n = node_types.len();
    let counts = trait_counts(params.ipb_num, params.dist_balance, bench, n, &params.node_type_ratios);
    let mut offset = 0;
    for (i, &c) in counts.iter().enumerate() {
        if pos < offset + c {
            return node_types[i];
        }
        offset += c;
    }
    node_types[n - 1]
}

/// Compute how many of each type a bench should contain.
/// When balance=0, each type gets its ratio share. When balance=1, bench specializes.
fn trait_counts(ipb: usize, balance: f64, bench: usize, n: usize, ratios: &[f64]) -> Vec<usize> {
    let mut counts = vec![0usize; n];
    for i in 0..n {
        let ideal = ratios[i] * ipb as f64;
        let fair_share = ideal;
        let specialized = if bench % n == i { ipb as f64 } else { 0.0 };
        counts[i] = (fair_share * (1.0 - balance) + specialized * balance).round() as usize;
    }
    adjust_bench_counts_to_sum(&mut counts, ipb);
    counts
}

/// Ensure bench counts sum to exactly ipb_num
fn adjust_bench_counts_to_sum(counts: &mut [usize], target: usize) {
    let current: usize = counts.iter().sum();
    if current == target {
        return;
    }
    if current < target {
        for _ in 0..(target - current) {
            if let Some(idx) = counts.iter().enumerate().max_by_key(|&(_, &c)| c).map(|(i, _)| i) {
                counts[idx] += 1;
            }
        }
    } else {
        for _ in 0..(current - target) {
            if let Some(idx) = counts.iter().enumerate().filter(|&(_, &c)| c > 0).max_by_key(|&(_, &c)| c).map(|(i, _)| i) {
                counts[idx] -= 1;
            }
        }
    }
}


/// Guarantee one node of each essential type, overriding `node_type_ratios` to do it.
///
/// S-118 refuses an unwalkable facility in `from_file`, but `cli/tunable/counts.rs`
/// (`--sweep ipb_num:1:10`, `--sensitivity`) and the web sliders build
/// `Parameters` field-by-field and never pass through it, so the guarantee belongs
/// where every caller reaches it. The ratios are a PROPORTION request that rounding
/// already overrides — `adjust_bench_counts_to_sum` dumps its remainder on trash — and
/// a facility that cannot be walked is not a smaller facility.
pub(super) fn ensure_essentials(nodes: &mut [Node]) {
    for &traits in &ESSENTIAL {
        if nodes.iter().any(|n| n.traits == traits) {
            continue;
        }
        let Some(victim) = spare(nodes) else {
            // ponytail: reachable only at exactly ONE instrument, where no
            // assignment can hold two required types. Named rather than left to
            // `pick_random_node`'s `no nodes of traits`.
            panic!(
                "a facility of {} instrument cannot hold both storage and measurement; \
                 raise bpa_num * ipb_num to at least {}",
                nodes.len(),
                ESSENTIAL.len()
            );
        };
        nodes[victim].traits = traits;
    }
}

/// Which node to convert: a bin first, else the last node whose own type survives
/// losing it. An essential type held by exactly one node is never the victim, so
/// filling the second essential cannot undo the first.
fn spare(nodes: &[Node]) -> Option<usize> {
    let count = |t: NodeTraits| nodes.iter().filter(|n| n.traits == t).count();
    let expendable = |n: &Node| !ESSENTIAL.contains(&n.traits) || count(n.traits) > 1;
    nodes
        .iter()
        .position(|n| n.traits == TRASH_TRAITS)
        .or_else(|| nodes.iter().rposition(expendable))
}

/// Compute the traversal cost between two nodes.
pub(super) fn edge_weight(a: &Node, b: &Node, params: &Parameters) -> f64 {
    if a.bench == b.bench {
        params.i2i_time
    } else {
        params.b2b_time
    }
}

#[cfg(test)]
mod tests;
