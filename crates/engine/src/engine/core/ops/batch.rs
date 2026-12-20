//! BATCHES (issue #26): a Multi instrument that states `batch = k` takes up to k entries, of
//! different experiments, into one run: the rule picks the first as always, then the next among
//! those it may still start (`Core::pick`), until k or the queue runs out. Nothing waits for a
//! batch to fill: a run starts with whoever is there. One failure draw stands for the run (the
//! first entry's, as for any Multi batch); the run lasts as long as its longest entry plus any
//! setup (`setup.rs`), and every entry in it starts and ends with it. Without `batch` a Multi
//! instrument serves one experiment's plates at a time, exactly as before.
//!
//! **Filling** (issue #41). With `batch_wait = w` an under-full batch waits: the instrument starts
//! only when k entries it may start are waiting, or when the longest-waiting of them has waited w
//! minutes since it joined, whichever comes first (a day-long stainer runs a full rack, or what it
//! has after w). Without it a run starts with whoever is there, as before.

use super::super::entry::{Entry, Map, NodeId};
use crate::engine::BatchFill;

/// Each batch instrument's runs and the entries they took (issue #47).
#[derive(Clone, Debug, Default)]
pub(in super::super) struct Fills(Map<NodeId, (usize, usize)>);

impl Fills {
    /// Every batch instrument's fill, in node order.
    pub fn report(&self, graph: &crate::graph::Graph) -> Vec<BatchFill> {
        let fill = |node: NodeId, runs: usize, entries: usize| {
            let k = graph.nodes[node].ops.batch.unwrap_or(1);
            BatchFill { node, name: graph.nodes[node].name.clone(), runs, fill_pct: 100.0 * entries as f64 / (runs * k) as f64 }
        };
        let mut out: Vec<BatchFill> = self.0.iter().map(|(&node, &(runs, entries))| fill(node, runs, entries)).collect();
        out.sort_by_key(|f| f.node);
        out
    }
}
use super::super::state::Core;
use crate::scheduler::Served;

impl Core<'_> {
    /// Does `node` hold off to fill its batch? If so it is woken when its wait runs out.
    pub(in super::super) fn filling(&mut self, node: NodeId) -> bool {
        let ops = &self.graph.nodes[node].ops;
        let (Some(k), Some(wait)) = (ops.batch, ops.batch_wait) else { return false };
        let may = self.startable(node);
        let queue = &self.servers.list[node].queue;
        let oldest = may.iter().map(|&i| queue[i].ready).fold(f64::INFINITY, f64::min);
        if may.len() >= k || may.is_empty() || self.now >= oldest + wait {
            return false;
        }
        self.reopen(node, oldest + wait);
        true
    }

    /// The entries `node` takes along with `head`: none unless it batches. A batch run is
    /// counted toward the instrument's fill.
    pub(in super::super) fn riders(&mut self, node: NodeId, head: &Entry) -> Vec<Entry> {
        let Some(k) = self.graph.nodes[node].ops.batch.filter(|_| !head.pinned()) else { return Vec::new() };
        let mut out = Vec::new();
        while out.len() + 1 < k {
            let Some(i) = self.pick(node) else { break };
            out.push(self.servers.list[node].take(i));
        }
        let fill = self.fills.0.entry(node).or_default();
        *fill = (fill.0 + 1, fill.1 + 1 + out.len());
        out
    }

    /// The run's minutes as served and as planned: its longest entry, plus the setup it pays, its
    /// attended load (`operators.rs`) and the move of a hotel's arm that brings it in
    /// (`carry/hotel.rs`).
    pub(in super::super) fn run_minutes(&mut self, node: NodeId, head: &Entry, riders: &[Entry]) -> (f64, f64) {
        let batch = || std::iter::once(head).chain(riders);
        let served = batch().map(|e| self.served_minutes(e, node)).fold(0.0, f64::max);
        let planned = batch().map(|e| e.minutes).fold(0.0, f64::max);
        let plates = batch().map(|e| usize::from(e.plates)).sum();
        let extra = if head.pinned() { 0.0 } else { self.prepare(node, plates) + self.load(node) + self.arm_in(node, head, riders) };
        (served + extra, planned + extra)
    }

    /// A refused run's riders: each is told it was not performed and routed again from `node`.
    pub(in super::super) fn unride(&mut self, node: NodeId, start: f64) {
        let riders = self.servers.list[node].take_riders();
        for entry in riders {
            self.session.on_complete(&Served { entry, node, start, end: self.now, minutes: 0.0, performed: false });
            self.record.rerouted(entry.exp);
            self.since.moved(&entry);
            self.route_and_travel(entry.retry(node), &[node]);
        }
    }
}
