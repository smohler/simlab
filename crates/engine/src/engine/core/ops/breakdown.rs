//! FAILURES per instrument (issue #29). An instrument may state its own `fail_rate` (the chance
//! of failing a step, in place of the run's; 0 for one that has not failed), its own `repair`
//! (minutes down, or a distribution of them, in place of the run's `downtime`), and an `mtbf`:
//! mean minutes of CALENDAR time between breakdowns, whatever it runs ("about once a month").
//!
//! A breakdown is a `Kind::Breakdown` drawn from the instrument's own stream (exponential gaps
//! of mean `mtbf`, `BREAK_SEED_SALT`), so it depends on neither the rule nor the workload. An
//! idle instrument goes down at once; a busy one when its service ends, because a running step
//! is never interrupted; one already down skips it. Going down is a failure's response with no
//! failed service: down for its repair (`Kind::Up` brings it back), and everything waiting there
//! routed again (`failure.rs`). The next breakdown is drawn from the end of the repair. Each is
//! reported in `Results.breakdowns`.

use super::super::entry::{Map, NodeId};
use super::super::events::Kind;
use super::super::state::Core;
use crate::engine::{experiment_seed, Breakdown};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

/// "BRKD". Owned by the breakdown and repair draws, one stream per instrument.
pub const BREAK_SEED_SALT: u64 = 0x42_52_4B_44;

/// The instruments that broke down while busy (they go down when their service ends), each
/// instrument's draw stream, and every breakdown so far.
#[derive(Debug, Default, Clone)]
pub(in super::super) struct Breakdowns {
    pending: Map<NodeId, ()>,
    rngs: Map<NodeId, StdRng>,
    pub list: Vec<Breakdown>,
}

impl Breakdowns {
    /// Failures are off from now on (a snapshot's continuation): no busy instrument goes down
    /// when its service ends.
    pub(in super::super) fn calm(&mut self) {
        self.pending.clear();
    }
}

impl Core<'_> {
    /// The first breakdown of every instrument that states an `mtbf`.
    pub(in super::super) fn schedule_breakdowns(&mut self) {
        let nodes: Vec<NodeId> = self.graph.nodes.iter().filter(|n| n.ops.mtbf.is_some()).map(|n| n.id).collect();
        for n in nodes {
            let at = self.now + self.gap(n);
            self.events.push(at, Kind::Breakdown(n));
        }
    }

    /// A [`Kind::Breakdown`] of `node`.
    pub(in super::super) fn breakdown(&mut self, node: NodeId) {
        let server = &self.servers.list[node];
        if server.is_down() {
            let at = self.now + self.gap(node);
            return self.events.push(at, Kind::Breakdown(node));
        }
        if server.is_idle() {
            return self.break_now(node);
        }
        self.breakdowns.pending.insert(node, ());
    }

    /// `node` finished a service: if it broke down meanwhile, it goes down now.
    pub(in super::super) fn break_if_pending(&mut self, node: NodeId) {
        if self.breakdowns.pending.remove(&node).is_some() && !self.servers.list[node].is_down() {
            self.break_now(node);
        }
    }

    /// `node` goes down now, for its repair, and its waiting work is routed again.
    fn break_now(&mut self, node: NodeId) {
        let until = self.now + self.repair_minutes(node);
        self.devices.mark_down(node, self.now, until);
        self.servers.list[node].down(until);
        self.events.push(until, Kind::Up(node));
        self.breakdowns.list.push(Breakdown { node, start: self.now, end: until });
        let waiting = self.servers.list[node].drain_movable();
        waiting.into_iter().for_each(|e| self.reoffer(e, node));
        let next = until + self.gap(node);
        self.events.push(next, Kind::Breakdown(node));
    }

    /// Minutes a failure keeps `node` down: its own repair, drawn, else the run's `downtime`.
    pub(in super::super) fn repair_minutes(&mut self, node: NodeId) -> f64 {
        let Some(repair) = self.graph.nodes[node].ops.repair.as_ref() else { return self.params.downtime };
        repair.sample(self.node_rng(node)).max(0.0)
    }

    /// Calendar minutes to `node`'s next breakdown: exponential, of mean its `mtbf`.
    fn gap(&mut self, node: NodeId) -> f64 {
        let mean = self.graph.nodes[node].ops.mtbf.expect("only an instrument with an mtbf breaks down");
        let u: f64 = self.node_rng(node).r#gen();
        -mean * (1.0 - u).ln()
    }

    fn node_rng(&mut self, node: NodeId) -> &mut StdRng {
        let seed = experiment_seed(self.seed, node) ^ BREAK_SEED_SALT;
        self.breakdowns.rngs.entry(node).or_insert_with(|| StdRng::seed_from_u64(seed))
    }
}
