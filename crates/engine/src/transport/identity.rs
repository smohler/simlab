//! One name for one instrument, on both sides of the wire.
//!
//! A `cloud` run has the same instrument twice: graph node `n` in this process, and
//! a container answering to `DEVICE_ID` in the fleet. Dispatching an operation means
//! naming the second from the first, and reading a completion means naming the first
//! from the second — so the mapping is stated once, here, rather than formatted
//! inline at each call site.
//!
//! **The convention is not invented here.** `devices.json` names
//! the devices and `net/bridge/src/lab.rs` names the equipment entries the same
//! way: `sim-device-{i}`, **1-based**, over the flat equipment list. That list is
//! built bench-major and slot-ordered within a bench (`lab.rs` `push_bench`), which
//! is exactly how `graph::Graph::build` numbers nodes — `bench = id / ipb_num`,
//! `pos = id % ipb_num`, traits assigned by walking the same per-bench slot counts
//! (`graph/layout.rs` `trait_counts`, which `lab.rs` `slot_counts` re-derives). So
//! node `n` IS equipment entry `n`, and the whole map is the off-by-one.
//!
//! Ungated on purpose: this is string formatting over `usize`, so it costs the
//! default build nothing and can be tested without the `cloud` feature or a fleet.
//! Getting it wrong is the silent failure — an off-by-one dispatches every operation
//! to the neighbouring instrument, the run completes, and only the numbers are wrong.

/// The one prefix. `lab.rs` `DEVICE_PREFIX` restates it (and
/// `devices.json` is built from that) because it cannot import from here; a change to
/// either is a change to both.
pub const DEVICE_PREFIX: &str = "sim-device-";

/// Graph node index -> container `DEVICE_ID`.
pub fn device_id(node: usize) -> String {
    format!("{DEVICE_PREFIX}{}", node + 1)
}

/// Container `DEVICE_ID` -> graph node index. `None` for anything this facility did
/// not name: a foreign id must not resolve to node 0, which is storage on bench 0
/// and would absorb the work of every device the host cannot account for.
pub fn node_index(device: &str) -> Option<usize> {
    let n: usize = device.strip_prefix(DEVICE_PREFIX)?.parse().ok()?;
    n.checked_sub(1)
}

/// S-35: the identity map, round-tripped over a real facility.
///
/// Inlined here rather than kept as `identitytests.rs`: `crates/engine/src/transport/` sits at the
/// 16-file limit, which CLAUDE.md answers with an inline test module. Moved verbatim.
#[cfg(test)]
mod tests {

    use super::*;
    use crate::parameters::Parameters;

    /// The large standard facility (`parameters/facility.rs`): 12 benches x 18 = 216.
    const BENCHES: usize = 12;
    const PER_BENCH: usize = 18;

    /// The convention itself, pinned against `net/bridge/src/lab.rs`, which
    /// `devices.json` is built from: 1-based, gapless, prefix included.
    #[test]
    fn the_names_are_one_based_and_gapless() {
        assert_eq!(device_id(0), "sim-device-1");
        assert_eq!(device_id(215), "sim-device-216");
        assert_eq!(node_index("sim-device-1"), Some(0));
        assert_eq!(node_index("sim-device-216"), Some(215));
    }

    /// A name this facility did not issue must not resolve. Returning node 0 would make
    /// storage on bench 0 absorb the work of every device the host cannot account for.
    #[test]
    fn a_foreign_or_malformed_id_resolves_to_no_node() {
        for bogus in ["sim-device-0", "sim-device-", "sim-device-x", "device-3", "", "3"] {
            assert_eq!(node_index(bogus), None, "'{bogus}' must not resolve to a node");
        }
    }

    /// The claim the map rests on: the graph numbers as many nodes as the facility has
    /// instruments, bench-major. If `Graph::build` ever renumbered, this fails here
    /// rather than silently dispatching to the neighbouring instrument.
    #[test]
    fn the_map_covers_exactly_the_graphs_nodes_bench_major() {
        let p = Parameters { bpa_num: BENCHES, ipb_num: PER_BENCH, ..Default::default() };
        let graph = crate::graph::Graph::build(&p);
        assert_eq!(graph.nodes.len(), BENCHES * PER_BENCH);
        for node in &graph.nodes {
            assert_eq!(node_index(&device_id(node.id)), Some(node.id));
            assert_eq!(node.bench, node.id / PER_BENCH, "node {} is not bench-major", node.id);
        }
    }
}
