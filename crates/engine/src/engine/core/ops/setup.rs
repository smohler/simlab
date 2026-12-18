//! SETUP (issue #26): an instrument that states a `setup` pays its minutes before a run when it
//! holds no preparation that is still good: made for at most `items` plates (a run's plates are
//! counted against it), for at most `lasts` minutes, and with `until_close` only until its hours
//! close (a reagent thrown away at night, so the first run of the morning pays again). A run
//! that needs a fresh one pays it at its start, inside the run: the instrument is busy for the
//! setup and the plates' visit spans it. A storage visit never pays one.

use super::super::entry::{Map, NodeId};
use super::super::state::Core;

/// The preparation an instrument holds: when it was made, and how many plates it has served.
#[derive(Debug, Clone, Copy)]
pub(in super::super) struct Prepared {
    made: f64,
    uses: usize,
}

/// Each instrument's preparation, once it has made one.
#[derive(Clone, Debug, Default)]
pub(in super::super) struct Preparations(Map<NodeId, Prepared>);

impl Core<'_> {
    /// A run of `plates` plates starts at `node` now: the setup minutes it pays (0 when its
    /// preparation is still good, or it needs none), and the preparation's count.
    pub(in super::super) fn prepare(&mut self, node: NodeId, plates: usize) -> f64 {
        let Some(setup) = self.graph.nodes[node].ops.setup.as_ref() else { return 0.0 };
        let minutes = setup.minutes;
        if self.still_good(node, plates) {
            self.preparations.0.get_mut(&node).expect("good, so made").uses += plates;
            return 0.0;
        }
        self.preparations.0.insert(node, Prepared { made: self.now, uses: plates });
        minutes
    }

    /// The setup minutes a one-plate run starting at `node` now would pay.
    pub(super) fn setup_due(&self, node: NodeId) -> f64 {
        let Some(setup) = self.graph.nodes[node].ops.setup.as_ref() else { return 0.0 };
        if self.still_good(node, 1) { 0.0 } else { setup.minutes }
    }

    /// Does `node`'s preparation still serve `plates` more plates now?
    fn still_good(&self, node: NodeId, plates: usize) -> bool {
        let (Some(setup), Some(p)) = (self.graph.nodes[node].ops.setup.as_ref(), self.preparations.0.get(&node)) else { return false };
        let room = setup.items.is_none_or(|k| p.uses + plates <= k);
        let fresh = setup.lasts.is_none_or(|l| self.now <= p.made + l);
        let open = !setup.until_close || self.now < self.hours_of(node).close_after(p.made);
        room && fresh && open
    }
}
