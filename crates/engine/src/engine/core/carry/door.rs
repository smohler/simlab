//! At the destination. A delivered job joins the instrument's queue as any job does after its
//! transit (`Core::arrive_at`). Its carrier is free at once when the instrument's `stack` has
//! room for its plates (a multi-plate group counts each) or the instrument can take them in now;
//! otherwise it HOLDS them at the door until one of the two is true
//! (`CarrierUse::holding_minutes`, the cost of arriving early). An entry held at the
//! door is in the queue, so the rule's pick sees it as it sees the stack: it may be loaded
//! straight from the carrier. A plate that finds the instrument idle and empty with no place in
//! a stack of 0 goes INTO it (`loaded`), and it is the one the instrument starts next.
//!
//! A LATE DELIVERY is one that finds its instrument idle and empty, nobody waiting and nothing
//! finished inside: it stood so, waiting for this plate, from when it freed (its last plate was
//! taken out, or its repair) or from when the move was asked for, whichever is later. Storage is
//! never counted: its robot does not wait for plates.

use super::super::entry::{EntryId, Job, NodeId};
use super::super::state::Core;
use crate::graph::STORAGE_TRAITS;

impl Core<'_> {
    /// A [`Kind::Deliver`](super::super::events::Kind::Deliver): unit `unit` brings `job` to `node`.
    /// The plates go into the stack when it has room for them, into the instrument when it can
    /// start them now, and otherwise wait at the door with their unit.
    pub(in super::super) fn deliver(&mut self, job: Job, node: NodeId, (minutes, asked): (f64, f64), unit: usize) {
        (self.carry.units[unit].at, self.carry.units[unit].arrives) = (node, None);
        self.note_late(node, asked);
        let Some(id) = self.arrive_at(job, node, minutes) else { return self.release_unit(unit) };
        let (waiting, stack) = (self.waiting(node), self.stack(node));
        if waiting <= stack {
            return self.release_unit(unit);
        }
        if self.room_now(node) && waiting - usize::from(job.plates) <= stack {
            self.carry.loaded.entry(node).or_default().push(id);
            return self.release_unit(unit);
        }
        self.carry.door.entry(node).or_default().push((id, unit, self.now));
        // A move waiting to take a finished plate out of `node` may now swap with this unit.
        self.assign_carriers();
    }

    /// Plates in `node`'s queue that wait in its stack: not held at its door, not handed in.
    pub(super) fn waiting(&self, node: NodeId) -> usize {
        let door = self.carry.door.get(&node).map_or(&[][..], Vec::as_slice);
        let loaded = self.carry.loaded.get(&node).map_or(&[][..], Vec::as_slice);
        let stacked = |id: &EntryId| !door.iter().any(|d| d.0 == *id) && !loaded.contains(id);
        self.servers.list[node].queue.iter().filter(|e| stacked(&e.id)).map(|e| usize::from(e.plates)).sum()
    }

    /// Plates `node` may keep waiting beside it: its `stack`, or its hotel's slots that no
    /// finished plate takes (`hotel.rs`); any number when it states neither.
    pub(super) fn stack(&self, node: NodeId) -> usize {
        let ops = &self.graph.nodes[node].ops;
        ops.hotel.map_or(ops.stack.unwrap_or(usize::MAX), |h| h.slots.saturating_sub(self.shelved(node)))
    }

    /// Can `node` take plates in now: idle, nothing finished inside, nothing handed in.
    fn room_now(&self, node: NodeId) -> bool {
        let s = &self.servers.list[node];
        s.is_idle() && s.held == 0 && !self.carry.loaded.contains_key(&node)
    }

    /// After every pass of an instant: a carrier whose entry left the queue (started, moved by a
    /// failure, expired) is free, and so is one whose plates now have room in the stack, in the
    /// order they came. True if any unit was freed.
    pub(in super::super) fn settle_doors(&mut self) -> bool {
        let mut nodes: Vec<NodeId> = self.carry.door.keys().chain(self.carry.loaded.keys()).copied().collect();
        nodes.sort_unstable();
        nodes.dedup();
        let freed = nodes.into_iter().fold(false, |freed, node| self.settle_door(node) | freed);
        let shelved = self.settle_hotels();
        self.assert_stacks();
        freed || shelved
    }

    fn settle_door(&mut self, node: NodeId) -> bool {
        self.loaded_left(node);
        let door = self.carry.door.remove(&node).unwrap_or_default();
        let (held, gone): (Vec<_>, Vec<_>) = door.into_iter().partition(|d| self.queued_plates(node, d.0).is_some());
        let freed = !gone.is_empty();
        gone.into_iter().for_each(|d| self.leave_door(d));
        if !held.is_empty() {
            self.carry.door.insert(node, held);
        }
        self.stack_from_door(node) || freed
    }

    /// Plates at `node`'s door go into its stack, in the order they came, while it has room.
    fn stack_from_door(&mut self, node: NodeId) -> bool {
        let mut freed = false;
        while let Some(&(id, ..)) = self.carry.door.get(&node).and_then(|d| d.first()) {
            if self.waiting(node) + self.queued_plates(node, id).unwrap_or(0) > self.stack(node) {
                break;
            }
            let door = self.carry.door.get_mut(&node).expect("found above");
            let d = door.remove(0);
            if door.is_empty() {
                self.carry.door.remove(&node);
            }
            self.leave_door(d);
            freed = true;
        }
        freed
    }

    /// The plates of entry `id` in `node`'s queue; `None` once it left the queue.
    fn queued_plates(&self, node: NodeId, id: EntryId) -> Option<usize> {
        self.servers.list[node].queue.iter().find(|e| e.id == id).map(|e| usize::from(e.plates))
    }

    /// An entry handed in that has started (or left the queue) is no longer waiting inside.
    fn loaded_left(&mut self, node: NodeId) {
        let Some(ids) = self.carry.loaded.remove(&node) else { return };
        let queue = &self.servers.list[node].queue;
        let left: Vec<EntryId> = ids.into_iter().filter(|id| queue.iter().any(|e| e.id == *id)).collect();
        if !left.is_empty() {
            self.carry.loaded.insert(node, left);
        }
    }

    /// The entries `node` may start: the one handed in, if any is, else all of `may`.
    pub(in super::super) fn handed(&self, node: NodeId, may: Vec<usize>) -> Vec<usize> {
        let Some(ids) = self.carry.loaded.get(&node) else { return may };
        let queue = &self.servers.list[node].queue;
        may.into_iter().filter(|&i| ids.contains(&queue[i].id)).collect()
    }

    /// The unit holding at the door is free; the time it held is the cost of an early arrival.
    fn leave_door(&mut self, (_, unit, since): (EntryId, usize, f64)) {
        self.carry.tally[self.carry.units[unit].pool].holding_minutes += self.now - since;
        self.release_unit(unit);
    }

    /// `node` became free to start a plate now (its last plate was taken out, or its repair).
    pub(in super::super) fn carry_freed(&mut self, node: NodeId) {
        if self.carry.on {
            self.carry.idle_since.insert(node, self.now);
        }
    }

    /// A delivery to an instrument idle and empty: late since it freed, or since the move was
    /// asked for if that is later.
    fn note_late(&mut self, node: NodeId, asked: f64) {
        if !self.can_take_now(node) || self.graph.nodes[node].traits == STORAGE_TRAITS {
            return;
        }
        let waited = self.now - self.carry.idle_since.get(&node).copied().unwrap_or(0.0).max(asked);
        if waited > 0.0 {
            self.carry.late = (self.carry.late.0 + 1, self.carry.late.1 + waited);
        }
    }

    /// Can `node` start a job now: idle, nothing finished inside, nobody waiting? Storage always
    /// can (its own robot queues plates).
    pub(in super::super) fn can_take_now(&self, node: NodeId) -> bool {
        let s = &self.servers.list[node];
        self.graph.nodes[node].traits == STORAGE_TRAITS || (s.is_idle() && s.held == 0 && s.queue.is_empty())
    }
}
