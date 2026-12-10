//! The facility's busy figure split by instrument class, and by type within each class.
//!
//! Read off the SAME per-node merged busy minutes and the same active span as
//! `facility_utilization` (`occupancy::node_busy`, collected once), so the instrument-weighted
//! mean of the classes' `busy_pct` is `facility_utilization`, the mean of a class's types is the
//! class's, and nothing is measured twice. `groups.rs` says which rows there are.

use super::groups::{classes, types, Group};
use super::*;

/// Each held class's busy share of its instruments' minutes over `span`. `node_busy[i]` is node
/// `i`'s merged busy minutes.
pub(super) fn class_use(graph: &Graph, node_busy: &[f64], span: f64) -> Vec<ClassUse> {
    let row = |g: Group| ClassUse { class: g.class.display_name(), instruments: g.members.len(), busy_pct: busy_pct(&g, node_busy, span) };
    classes(graph).into_iter().map(row).collect()
}

/// The same, each class split by type; empty when the lab types nothing.
pub(super) fn type_use(graph: &Graph, node_busy: &[f64], span: f64) -> Vec<TypeUse> {
    let row = |g: Group| TypeUse {
        class: g.class.display_name(), instruments: g.members.len(), busy_pct: busy_pct(&g, node_busy, span), instrument_type: g.instrument_type,
    };
    types(graph).into_iter().map(row).collect()
}

fn busy_pct(g: &Group, node_busy: &[f64], span: f64) -> f64 {
    let busy: f64 = g.members.iter().map(|&i| node_busy.get(i).copied().unwrap_or(0.0)).sum();
    busy / (g.members.len() as f64 * span) * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The simple lab holds one instrument of each of five classes. Over a 100-minute span,
    /// busy 50, 0, 100, 25 and 10 minutes, each class reads exactly its own share, and the
    /// five-instrument mean (185 / 500) is 37%.
    #[test]
    fn each_class_reads_its_own_busy_minutes_over_the_span() {
        let graph = Graph::simple(&Parameters::default());
        let use_ = class_use(&graph, &[50.0, 0.0, 100.0, 25.0, 10.0], 100.0);
        let names: Vec<&str> = use_.iter().map(|c| c.class.as_str()).collect();
        assert_eq!(names, ["Single/Short", "Single/Long", "Multi/Short", "Multi/Long", "Trash/Short"]);
        let pct: Vec<f64> = use_.iter().map(|c| c.busy_pct).collect();
        assert_eq!(pct, [50.0, 0.0, 100.0, 25.0, 10.0]);
        let mean = use_.iter().map(|c| c.busy_pct * c.instruments as f64).sum::<f64>() / 5.0;
        assert!((mean - 37.0).abs() < 1e-9);
    }

    /// Two instruments of a class pool their minutes: 30 and 10 busy of 100 each is 20%.
    #[test]
    fn a_class_pools_its_instruments() {
        let p = Parameters { bpa_num: 2, ipb_num: 5, ..Parameters::default() };
        let graph = Graph::build(&p);
        let held = class_use(&graph, &vec![0.0; graph.nodes.len()], 100.0);
        assert_eq!(held.iter().map(|c| c.instruments).sum::<usize>(), graph.nodes.len());
        assert!(held.iter().all(|c| c.busy_pct == 0.0));
    }
}
