//! What a continuation changes in its copy before it runs: a rule opened at the instant is told
//! what is under way (`opened`), and failures may be turned off from the instant (`calm`).

use super::super::entry::{Entry, ExpId, NodeId};
use super::super::events::Kind;
use super::super::servers::ServerState;
use super::super::state::Core;
use crate::graph::Graph;
use crate::parameters::Parameters;

impl Core<'_> {
    /// The run's session was replaced by one opened at `now` (`Snapshot::resume_under`). The old
    /// session's timer is dropped, and the new one hears what is under way as the hooks it would
    /// have heard: `on_join` for every experiment that arrived and has not left (at its arrival),
    /// `on_admit` for every admitted one (at its admission), then, instrument by instrument, an
    /// `on_enqueue` and an `on_start` for what is in service and an `on_enqueue` for what waits in
    /// the queue. It is not told the past (finished services, failures, experiments that left) nor
    /// work on its way to a queue, which it hears of when it joins one. Its timer is then armed.
    pub(super) fn opened(&mut self) {
        self.events.retain(|k| *k != Kind::Timer);
        self.armed = f64::NEG_INFINITY;
        self.tell_arrived();
        (0..self.servers.list.len()).for_each(|node| self.tell_queued(node));
        self.arm_timer();
    }

    fn tell_arrived(&mut self) {
        let admitted: Vec<ExpId> = self.tracks.keys().copied().collect();
        let joined = in_order(self.gate.backlog().iter().chain(&admitted).map(|&e| (self.submitted_at(e), e)).collect());
        joined.into_iter().for_each(|(at, e)| self.session.on_join(self.exps.get(e), at));
        let admitted = in_order(admitted.into_iter().map(|e| (self.record.admitted(e), e)).collect());
        admitted.into_iter().for_each(|(at, e)| self.session.on_admit(e, at));
    }

    fn tell_queued(&mut self, node: NodeId) {
        let server = &self.servers.list[node];
        let serving: Vec<Entry> = match &server.state {
            ServerState::Busy { entry, .. } => std::iter::once(*entry).chain(server.riders.iter().copied()).collect(),
            _ => Vec::new(),
        };
        let (queue, start) = (server.queue.clone(), self.service.values().filter(|s| s.0 == node).map(|s| s.1).fold(self.now, f64::min));
        for e in &serving {
            self.session.on_enqueue(e, node, self.exps.get(e.exp));
            self.session.on_start(e, node, start);
        }
        queue.iter().for_each(|e| self.session.on_enqueue(e, node, self.exps.get(e.exp)));
    }

    /// No service fails and no instrument breaks down from the instant on: the breakdowns
    /// waiting in the heap or for a service to end are dropped. What is down stays down until its
    /// repair. The rest is the graph and parameters [`calm`] makes.
    pub(super) fn calm(&mut self) {
        self.events.retain(|k| !matches!(k, Kind::Breakdown(_)));
        self.breakdowns.calm();
    }
}

/// `graph` and `params` with failures off: every instrument's chance of failing a step is 0, and
/// none states a time between breakdowns.
pub(super) fn calm(graph: &Graph, params: &Parameters) -> (Graph, Parameters) {
    let mut graph = graph.clone();
    for node in &mut graph.nodes {
        (node.ops.fail_rate, node.ops.mtbf) = (Some(0.0), None);
    }
    (graph, Parameters { fail_rate: 0.0, ..params.clone() })
}

/// By instant, then by id.
fn in_order(mut v: Vec<(f64, ExpId)>) -> Vec<(f64, ExpId)> {
    v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    v
}
