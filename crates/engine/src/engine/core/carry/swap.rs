//! The SWAP at a blocked door, and the STACK INVARIANT.
//!
//! Holding at the door and blocking together allow a circular wait: a unit holding plates at the
//! door of an instrument that has a finished plate inside waits for the instrument, and the
//! instrument waits for a unit to take that plate out. When every unit that could take it out is
//! holding at such a door, nothing moves again (Coffman, Elphick and Shoshani 1971). With a stack
//! of 0, one unit and one instrument suffice: the unit brings a plate while the instrument serves
//! another, and the service ends.
//!
//! So when no free unit can take a move that picks a finished plate out of an instrument, a unit
//! holding at that instrument's door whose kind serves the move SWAPS: its plates go in (they
//! start next, `door.rs`'s `loaded`), and it takes the finished plate out on that move, which
//! needs no further resource. It swaps whatever its shift: it is already at work there.
//!
//! The swap is not proved to remove every deadlock. It breaks the wait of a unit at the door of
//! the very instrument the waiting move empties; a longer cycle through units of kinds that serve
//! different benches can still close, and the run then ends with work unfinished and says so.
//!
//! The invariant: after every pass of an instant, no instrument has more plates waiting in its
//! stack than the stack holds (plates at its door and handed in are not waiting there), except a
//! down instrument, which keeps what it held when it failed. It is asserted, so a violation stops
//! the run loudly.

use super::super::entry::NodeId;
use super::super::state::Core;

impl Core<'_> {
    /// Each waiting move no free unit could take, oldest first, that a unit holding at a door can
    /// make by swapping, is made by it.
    pub(super) fn swap_at_doors(&mut self) {
        let mut i = 0;
        while i < self.carry.pending.len() {
            let Some((x, k)) = self.swap_door(i) else {
                i += 1;
                continue;
            };
            let u = self.swap(x, k);
            let mv = self.carry.pending.remove(i);
            self.start_trip(u, mv);
        }
    }

    /// Where move `i` can be made by a swap: an instrument it takes a finished plate out of, and
    /// the place in that instrument's door of the first unit holding there whose kind serves the
    /// move.
    fn swap_door(&self, i: usize) -> Option<(NodeId, usize)> {
        let mv = &self.carry.pending[i];
        let benches = self.benches(mv);
        let fits = |u: usize| benches.iter().all(|&b| self.carry.pools[self.carry.units[u].pool].serves(b));
        let inside = |&(x, p): &(NodeId, u16)| self.carry.inside.get(&x).is_some_and(|v| v.contains(&(mv.job.exp, p)));
        mv.pickups.iter().filter(|p| inside(p)).find_map(|&(x, _)| Some((x, self.carry.door.get(&x)?.iter().position(|d| fits(d.1))?)))
    }

    /// The `k`-th unit at `x`'s door puts its plates in and is free to take the finished one out.
    fn swap(&mut self, x: NodeId, k: usize) -> usize {
        let door = self.carry.door.get_mut(&x).expect("a unit holds there");
        let (id, u, since) = door.remove(k);
        if door.is_empty() {
            self.carry.door.remove(&x);
        }
        self.carry.loaded.entry(x).or_default().push(id);
        let unit = &mut self.carry.units[u];
        unit.load = None;
        let t = &mut self.carry.tally[unit.pool];
        (t.holding_minutes, t.busy_minutes) = (t.holding_minutes + self.now - since, t.busy_minutes + self.now - unit.busy.take().expect("holding"));
        u
    }

    /// The stack invariant, at the end of a pass (`settle_doors`).
    pub(super) fn assert_stacks(&self) {
        for &node in &self.carry.stacked {
            let (waiting, stack, s) = (self.waiting(node), self.stack(node), &self.servers.list[node]);
            assert!(s.is_down() || waiting <= stack, "at {}: {} plates wait beside node {node}, whose stack holds {stack}", self.now, waiting);
        }
    }
}
