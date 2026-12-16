//! Which of a lab's zones are ONE-BATCH CELLS: `batches = 1`, and on each copy at most one
//! instrument of each kind (class and type, storage included). A batch in such a cell has one
//! candidate at every routing and is alone in every queue it joins, so the only decisions a rule
//! makes about it are which waiting batch enters next (its admission pick) and which free copy it
//! gets (its router, over copies that are all empty). A rule that only routes, admitting first
//! come first served, then runs the cell at fcfs's times, on a copy of its own choosing. Front ends say so wherever rules
//! are compared on such a lab (`tests/it/textbook/workcells.rs` pins it).

use std::collections::HashSet;

use super::{Graph, TRASH_TRAITS};

impl Graph {
    /// The names of the lab's one-batch cells, in the order the lab states its zones.
    pub fn one_batch_cells(&self) -> Vec<String> {
        let Some(lab) = &self.lab else { return Vec::new() };
        lab.zones.iter().filter(|z| z.batches == Some(1) && self.one_of_each(&z.name)).map(|z| z.name.clone()).collect()
    }

    /// No copy of `zone` holds two instruments of one kind.
    fn one_of_each(&self, zone: &str) -> bool {
        let mut seen = HashSet::new();
        let held = self.nodes.iter().filter(|n| n.ops.zone.as_deref() == Some(zone) && n.traits != TRASH_TRAITS);
        held.into_iter().all(|n| seen.insert((n.ops.copy, n.traits, n.instrument_type.clone())))
    }
}
