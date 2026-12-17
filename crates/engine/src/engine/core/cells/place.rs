//! Placing an admitted experiment in one copy of its zone, by the run's rule.
//!
//! The candidates are the instruments of the experiment's FIRST step (in plan order) that some
//! open copy holds (a copy is open when it has room for the experiment's plates and fewer than
//! `batches` in progress; an instrument serves the step by class, and by type if it names one):
//! those that are up, or all of them when none is, as routing offers them. Each stands as it does
//! now (`Server::candidate`: its queue, what it is serving, what is on its way there), reached
//! after the plate's real way there: its retrieval at a storage node of that copy with a free slot
//! (or one in no zone), as that node's queue stands, then the carry; the earliest such
//! ([`Core::reach`]). So a copy whose storage is still retrieving an experiment admitted a moment
//! ago is reached later than an idle one. The rule's `Session::route` picks one, and its copy is
//! the experiment's: no formula of the core's own decides, and a tie is the rule's tie-break.
//!
//! When no open copy holds an instrument of any of its steps, the candidates are the copies'
//! storage nodes for its plate 0's retrieval, transit 0, as `take_slot` offers them. A zone whose
//! copies hold nothing the experiment uses is refused before a run (`protocol::scenario`).

use super::super::entry::{ExpId, Job, NodeId, Visit};
use super::super::gate::Admission;
use super::super::state::Core;
use super::in_copy;
use crate::graph::{NodeCapacity, STORAGE_TRAITS};
use crate::scheduler::Candidate;

impl Core<'_> {
    /// `a.exp` entered: if its zone has a table, it is placed in a copy and counts against it.
    pub(in super::super) fn place(&mut self, a: &Admission) {
        let Some(zone) = self.zone_of(a.exp) else { return };
        let Some(t) = self.cells.table(zone) else { return };
        let copy = if self.cells.copies(t).count() == 1 { 1 } else { self.choose(a, zone, t) };
        self.cells.enter(a.exp, t, copy);
    }

    /// The copy the rule's router picks, among the open copies.
    fn choose(&mut self, a: &Admission, zone: &str, t: usize) -> u16 {
        let room = |c: u16| self.slots.free_where(|n| in_copy(self.graph, n, zone, c));
        let open: Vec<u16> = self.cells.copies(t).filter(|&c| self.cells.open(t, c) && room(c) >= a.slotted).collect();
        let ours = |n: &NodeId| self.graph.nodes[*n].ops.copy.is_some_and(|c| open.contains(&c) && in_copy(self.graph, *n, zone, c));
        let (job, cands) = match self.first_step(a.exp, &ours) {
            Some((job, nodes)) => (job, self.candidates(job.exp, &nodes, |n| self.reach(a.exp, zone, n), |n| self.minutes_for(job, n))),
            None => self.first_store(a.exp, &ours),
        };
        let node = self.ask(job, cands[0].node, &cands);
        self.graph.nodes[node].ops.copy.expect("a candidate is on a copy")
    }

    /// `exp`'s first step that an instrument `ours` allows serves, and those instruments.
    fn first_step(&self, exp: ExpId, ours: &dyn Fn(&NodeId) -> bool) -> Option<(Job, Vec<NodeId>)> {
        let plan = self.exps.plan(exp);
        plan.steps.iter().enumerate().find_map(|(j, step)| {
            let may: Vec<NodeId> = self.layout.class(step.class).iter().copied().filter(|n| ours(n) && self.graph.nodes[*n].serves(step.instrument_type.as_deref())).collect();
            (!may.is_empty()).then(|| (self.step_job(exp, j as u16), self.up_or_all(may)))
        })
    }

    /// Plate 0's retrieval at the storage nodes `ours` allows, transit 0.
    fn first_store(&self, exp: ExpId, ours: &dyn Fn(&NodeId) -> bool) -> (Job, Vec<Candidate>) {
        let stores: Vec<NodeId> = self.layout.class(STORAGE_TRAITS).iter().copied().filter(ours).collect();
        assert!(!stores.is_empty(), "experiment {exp}: its zone's copies hold nothing it uses (refused before a run)");
        let job = self.storage_job(exp, 0, Visit::Retrieve, stores[0]);
        (job, self.candidates(job.exp, &self.up_or_all(stores), |_| 0.0, |n| self.minutes_for(job, n)))
    }

    /// Minutes until `exp`'s plate 0 can reach `node`: its retrieval at a storage node of `node`'s
    /// copy with a free slot, as that node's queue stands, and the carry from there; the earliest.
    fn reach(&self, exp: ExpId, zone: &str, node: NodeId) -> f64 {
        let c = self.graph.nodes[node].ops.copy.expect("a candidate is on a copy");
        let stores: Vec<NodeId> = self.slots.free_nodes().into_iter().filter(|&s| in_copy(self.graph, s, zone, c)).collect();
        let job = self.storage_job(exp, 0, Visit::Retrieve, node);
        let retrieved = self.candidates(job.exp, &stores, |_| 0.0, |s| self.minutes_for(job, s));
        let via = retrieved.iter().map(|s| s.finish_est - self.now + self.layout.transit(s.node, node)).fold(f64::INFINITY, f64::min);
        if via.is_finite() { via } else { 0.0 }
    }

    /// Step `step` of `exp` as routing would send it: its group on a Multi instrument, else its
    /// first plate.
    fn step_job(&self, exp: ExpId, step: u16) -> Job {
        let plan = self.exps.plan(exp);
        let s = &plan.steps[step as usize];
        let visit = if super::super::hold::is_measure(&plan, step) { Visit::Measure } else { Visit::Process };
        let multi = s.class.capacity == NodeCapacity::MultiSample;
        let (plate, plates) = if multi { (None, s.plates.len() as u16) } else { (s.plates.first().copied(), 1) };
        Job { exp, step, visit, plate, plates, time_sensitive: s.max_wait.is_some(), attempts: 0, from: 0 }
    }

    /// The instruments of `nodes` that are up, or all of them when none is.
    fn up_or_all(&self, nodes: Vec<NodeId>) -> Vec<NodeId> {
        let up: Vec<NodeId> = nodes.iter().copied().filter(|&n| !self.servers.list[n].is_down()).collect();
        if up.is_empty() { nodes } else { up }
    }
}
