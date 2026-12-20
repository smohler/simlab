//! PLATE HOTELS (`hotel = b`, `lab_manifest::carry`): `b` slots beside an instrument, served by
//! the instrument's own arm, shared by the plates waiting to go in and the finished plates
//! waiting for a carrier.
//!
//! - A carrier delivering to the instrument puts its plates into free slots and is released: the
//!   hotel is the instrument's stack, of the slots no finished plate takes (`door.rs`'s
//!   `Core::stack`). It holds at the door only when no slot is free and the instrument cannot
//!   start the plates now.
//! - When a run ends, at the end of that pass of the instant (`settle_hotels`, so a carrier
//!   already there takes its plate straight out), the arm puts its finished plates into free
//!   slots: one move of the instrument's `hotel_arm` minutes, the run's plates being one load as
//!   a carrier's are. The instrument is free again when the move ends (`Kind::Shelved`). If no slot is free for
//!   them but a plate waits in the hotel whose slots would take them, the arm SWAPS: the rule
//!   picks, among those plates, the one the instrument serves next (its `Session::pick`), the
//!   arm takes it in and the finished plates take its slots. So a full hotel never deadlocks
//!   with its instrument: the instrument is blocked, its finished plates waiting INSIDE for a
//!   carrier as without a hotel (`held.rs`), only when the hotel is full of finished plates and
//!   none waits to go in, and the arm takes them out as soon as a carrier frees a slot.
//! - A carrier collects a finished plate from the hotel (`Kind::Pickup`), freeing its slot.
//! - The arm's move IN, from a slot to the instrument, is part of the run, as an operator's
//!   `load` is (`ops/batch.rs`): a run whose plates waited in the hotel takes `hotel_arm` minutes
//!   more. Plates a carrier hands in straight from the door, and a plate served again in place,
//!   never waited in a slot and pay none.
//!
//! Rules read the hotel as they read a stack: `Server::shelved` counts the finished plates in it
//! (pickups that block nothing), and a slot no plate takes is a place for an incoming one.
//!
//! The invariant, asserted after every pass of an instant: no hotel holds more plates than its
//! slots (a down instrument excepted, as for a stack). `HotelUse` reports the minutes each hotel
//! was full, the arm's moves and minutes, and the swaps.

use super::super::entry::{Entry, EntryId, ExpId, Map, NodeId};
use super::super::events::Kind;
use super::super::state::Core;
use crate::engine::HotelUse;
use crate::graph::Graph;

/// The hotels' state: the finished plates in each, the instruments whose arm is putting plates
/// into it, the entries the arm swapped in, since when each full hotel has been full, and the tally.
#[derive(Clone, Debug, Default)]
pub(super) struct Hotels {
    nodes: Vec<NodeId>,
    shelf: Map<NodeId, Vec<(ExpId, u16)>>,
    arming: Map<NodeId, ()>,
    armed: Vec<EntryId>,
    full_since: Map<NodeId, f64>,
    tally: HotelUse,
}

impl Hotels {
    /// The lab's hotels, each empty.
    pub fn of(graph: &Graph) -> Self {
        let hotels: Vec<(NodeId, usize)> = graph.nodes.iter().filter_map(|n| Some((n.id, n.ops.hotel?.slots))).collect();
        let tally = HotelUse { instruments: hotels.len(), slots: hotels.iter().map(|h| h.1).sum(), ..HotelUse::default() };
        Self { nodes: hotels.into_iter().map(|h| h.0).collect(), tally, ..Self::default() }
    }
}

impl Core<'_> {
    /// Finished plates in `node`'s hotel.
    pub(super) fn shelved(&self, node: NodeId) -> usize {
        self.carry.hotels.shelf.get(&node).map_or(0, Vec::len)
    }

    /// Does plate `plate` of `exp` wait at `node` for a carrier, inside it or in its hotel?
    pub(super) fn awaits_pickup(&self, node: NodeId, exp: ExpId, plate: u16) -> bool {
        let has = |m: &Map<NodeId, Vec<(ExpId, u16)>>| m.get(&node).is_some_and(|v| v.contains(&(exp, plate)));
        has(&self.carry.inside) || has(&self.carry.hotels.shelf)
    }

    /// The finished plates inside `node` go into its hotel when it has slots for them, or by a
    /// swap; otherwise they wait inside for a carrier. True if the arm moved them.
    fn shelve(&mut self, node: NodeId) -> bool {
        let Some(hotel) = self.graph.nodes[node].ops.hotel else { return false };
        let k = self.carry.inside.get(&node).map_or(0, Vec::len);
        if k == 0 || self.carry.hotels.arming.contains_key(&node) {
            return false;
        }
        if self.free_slots(node) < k && !self.swap_in(node, k) {
            return false;
        }
        self.arm_out(node, hotel.arm);
        true
    }

    /// Slots of `node`'s hotel no plate takes.
    fn free_slots(&self, node: NodeId) -> usize {
        self.stack(node).saturating_sub(self.waiting(node))
    }

    /// No slot for the `k` finished plates: the arm takes in the waiting plate the rule picks
    /// among those whose slots would take them. True if one was.
    fn swap_in(&mut self, node: NodeId, k: usize) -> bool {
        let free = self.free_slots(node);
        let queue = &self.servers.list[node].queue;
        let fits: Vec<usize> = (0..queue.len()).filter(|&i| self.in_slot(node, &queue[i]) && free + usize::from(queue[i].plates) >= k).collect();
        if fits.is_empty() {
            return false;
        }
        let i = self.asked(node, &fits, |session, ctx, rng| session.pick(ctx, rng));
        assert!(i < fits.len(), "the rule picked entry {i} of {} waiting in the hotel of node {node}", fits.len());
        let id = self.servers.list[node].queue[fits[i]].id;
        self.carry.loaded.entry(node).or_default().push(id);
        self.carry.hotels.armed.push(id);
        self.carry.hotels.tally.swaps += 1;
        true
    }

    /// Does `e`, in `node`'s queue, wait in a slot: carried there, not held at the door, not
    /// handed in?
    fn in_slot(&self, node: NodeId, e: &Entry) -> bool {
        let door = self.carry.door.get(&node).is_some_and(|d| d.iter().any(|x| x.0 == e.id));
        let loaded = self.carry.loaded.get(&node).is_some_and(|l| l.contains(&e.id));
        e.from != node && !door && !loaded
    }

    /// The arm puts the finished plates inside `node` into its hotel, taking `arm` minutes; the
    /// instrument starts nothing until then.
    fn arm_out(&mut self, node: NodeId, arm: f64) {
        let plates = self.carry.inside.remove(&node).expect("finished plates inside");
        self.carry.blocked_minutes += self.now - self.carry.held_since.remove(&node).unwrap_or(self.now);
        self.carry.hotels.shelf.entry(node).or_default().extend(plates);
        self.servers.list[node].shelved = self.shelved(node) as u16;
        self.carry.hotels.arming.insert(node, ());
        self.arm_moved(arm);
        self.events.push(self.now + arm, Kind::Shelved(node));
    }

    fn arm_moved(&mut self, minutes: f64) {
        let t = &mut self.carry.hotels.tally;
        (t.arm_moves, t.arm_minutes) = (t.arm_moves + 1, t.arm_minutes + minutes);
    }

    /// A [`Kind::Shelved`]: `node`'s finished plates are in its hotel, and it is free.
    pub(super) fn shelved_now(&mut self, node: NodeId) {
        self.carry.hotels.arming.remove(&node);
        self.servers.list[node].held = 0;
        self.carry_freed(node);
        self.servers.touch(node);
    }

    /// Plate `plate` of `exp` leaves `node`'s hotel, if it is there: its slot is free.
    pub(super) fn off_shelf(&mut self, node: NodeId, exp: ExpId, plate: u16) -> bool {
        let Some(shelf) = self.carry.hotels.shelf.get_mut(&node) else { return false };
        let Some(at) = shelf.iter().position(|&x| x == (exp, plate)) else { return false };
        shelf.remove(at);
        if shelf.is_empty() {
            self.carry.hotels.shelf.remove(&node);
        }
        self.servers.list[node].shelved = self.shelved(node) as u16;
        true
    }

    /// The minutes the arm takes to bring a run in from `node`'s hotel: its `hotel_arm` when an
    /// entry of the run waited in a slot (or was swapped in), else none.
    pub(in super::super) fn arm_in(&mut self, node: NodeId, head: &Entry, riders: &[Entry]) -> f64 {
        let Some(hotel) = self.graph.nodes[node].ops.hotel else { return 0.0 };
        let run = || std::iter::once(head).chain(riders);
        let slotted = run().any(|e| self.in_slot(node, e) || self.carry.hotels.armed.contains(&e.id));
        self.carry.hotels.armed.retain(|id| !run().any(|e| e.id == *id));
        if !slotted {
            return 0.0;
        }
        self.arm_moved(hotel.arm);
        hotel.arm
    }

    /// After every pass of an instant: an instrument whose finished plates wait inside puts them
    /// into its hotel once it has slots for them; then each hotel's full minutes, and the
    /// invariant. True if an arm moved.
    pub(super) fn settle_hotels(&mut self) -> bool {
        let mut moved = false;
        for i in 0..self.carry.hotels.nodes.len() {
            let node = self.carry.hotels.nodes[i];
            moved |= self.shelve(node);
            self.note_full(node);
        }
        moved
    }

    /// Is `node`'s hotel full now, and since when; no hotel holds more than its slots.
    fn note_full(&mut self, node: NodeId) {
        let slots = self.graph.nodes[node].ops.hotel.map_or(0, |h| h.slots);
        let taken = self.waiting(node) + self.shelved(node);
        assert!(self.servers.list[node].is_down() || taken <= slots, "at {}: {taken} plates in the hotel of node {node}, which has {slots} slots", self.now);
        let hotels = &mut self.carry.hotels;
        match (taken >= slots, hotels.full_since.get(&node).copied()) {
            (true, None) => _ = hotels.full_since.insert(node, self.now),
            (false, Some(since)) => {
                hotels.full_since.remove(&node);
                hotels.tally.full_minutes += self.now - since;
            }
            _ => {}
        }
    }

    /// What the hotels did over the run, `None` on a lab without any.
    pub(super) fn hotel_report(&self) -> Option<HotelUse> {
        let hotels = &self.carry.hotels;
        let open: f64 = hotels.full_since.values().map(|since| self.now - since).sum();
        (!hotels.nodes.is_empty()).then_some(HotelUse { full_minutes: hotels.tally.full_minutes + open, ..hotels.tally })
    }
}
