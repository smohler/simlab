//! At the destination. A delivered job joins the instrument's queue as any job does after its
//! transit (`Core::arrive_at`), and its carrier is free there.
//!
//! A LATE DELIVERY is one that finds its instrument idle with nobody waiting: the instrument stood
//! empty waiting for this plate, from when it last freed (its last service ended, or its repair)
//! or from when the move was asked for, whichever is later. Storage is never counted: its robot
//! does not wait for plates. The run reports how many and their minutes (`Carriers`).

use super::super::entry::{Job, NodeId};
use super::super::state::Core;
use crate::graph::STORAGE_TRAITS;

impl Core<'_> {
    /// A [`Kind::Deliver`](super::super::events::Kind::Deliver): unit `unit` brings `job` to `node`.
    pub(in super::super) fn deliver(&mut self, job: Job, node: NodeId, (minutes, asked): (f64, f64), unit: usize) {
        self.carry.units[unit].at = node;
        self.note_late(node, asked);
        self.arrive_at(job, node, minutes);
        self.release_unit(unit);
    }

    /// `node` became free to start a plate now (its service ended, or its repair).
    pub(in super::super) fn carry_freed(&mut self, node: NodeId) {
        if self.carry.on {
            self.carry.idle_since.insert(node, self.now);
        }
    }

    /// A delivery to an instrument idle with nobody waiting: late since it freed, or since the
    /// move was asked for if that is later.
    fn note_late(&mut self, node: NodeId, asked: f64) {
        let s = &self.servers.list[node];
        if !(s.is_idle() && s.queue.is_empty()) || self.graph.nodes[node].traits == STORAGE_TRAITS {
            return;
        }
        let waited = self.now - self.carry.idle_since.get(&node).copied().unwrap_or(0.0).max(asked);
        if waited > 0.0 {
            self.carry.late = (self.carry.late.0 + 1, self.carry.late.1 + waited);
        }
    }
}
