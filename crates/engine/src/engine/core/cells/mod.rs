//! WORKCELLS, in the event core (`[[zone]]`, `graph/copies.rs`): a zone built as `copies` of its
//! benches, with at most `batches` experiments in progress in one copy.
//!
//! - **Room.** An experiment of a zone with a table may use the free storage slots of ONE copy (its
//!   own, and those in no zone), and only of a copy holding fewer than `batches` experiments. The
//!   gate's `room` for it is the most any such copy has ([`room`]), so with every copy full the
//!   committed pick waits at the head of the line, as any pick that does not fit does.
//! - **Placement** (`place.rs`). At admission the experiment is placed in one copy, chosen by the
//!   run's rule through its own router: `Session::route` over the instruments of its first visit
//!   that the open copies hold, on the queues as they stand. The chosen instrument's copy binds the
//!   experiment, and from then on every step and its storage stay there ([`Cells::copy_of`]).
//! - **Counting.** An experiment counts against its copy from admission until it leaves
//!   (`finish_if_done`).
//!
//! A lab without `[[zone]]` has no tables: nothing here is consulted, and a run is as before.

mod place;

use super::entry::{ExpId, Map, NodeId};
use super::gate::Slots;
use crate::graph::Graph;
use crate::graph::lab::Zone;

/// The tables, the experiments in progress in each copy, and each placed experiment's copy.
#[derive(Clone, Debug, Default)]
pub(super) struct Cells {
    zones: Vec<Zone>,
    running: Map<(usize, u16), usize>,
    placed: Map<ExpId, (usize, u16)>,
}

impl Cells {
    /// The lab's tables (none on a random layout or a lab without `[[zone]]`).
    pub fn of(graph: &Graph) -> Self {
        Self { zones: graph.lab.as_ref().map(|l| l.zones.clone()).unwrap_or_default(), ..Self::default() }
    }

    /// The table of `zone`, by index, if the lab states one.
    pub fn table(&self, zone: &str) -> Option<usize> {
        self.zones.iter().position(|z| z.name == zone)
    }

    /// The copies of table `t`, numbered from 1.
    pub fn copies(&self, t: usize) -> std::ops::RangeInclusive<u16> {
        1..=u16::try_from(self.zones[t].copies).expect("the instrument ceiling bounds the copies")
    }

    /// May copy `c` of table `t` take one more experiment?
    pub fn open(&self, t: usize, c: u16) -> bool {
        self.zones[t].batches.is_none_or(|most| self.running.get(&(t, c)).copied().unwrap_or(0) < most)
    }

    /// The copy `exp` was placed in, if it was.
    pub fn copy_of(&self, exp: ExpId) -> Option<u16> {
        self.placed.get(&exp).map(|&(_, c)| c)
    }

    /// `exp` is placed in copy `c` of table `t`, and counts against it.
    pub fn enter(&mut self, exp: ExpId, t: usize, c: u16) {
        self.placed.insert(exp, (t, c));
        *self.running.entry((t, c)).or_default() += 1;
    }

    /// `exp` left: its copy has room for one more.
    pub fn leave(&mut self, exp: ExpId) {
        let Some(at) = self.placed.remove(&exp) else { return };
        *self.running.get_mut(&at).expect("an experiment entered its copy") -= 1;
    }
}

/// Is `node` one an experiment placed in copy `c` of `zone` may use? Its zone's (in that copy, if
/// the zone is built more than once) or in no zone.
pub(super) fn in_copy(graph: &Graph, node: NodeId, zone: &str, c: u16) -> bool {
    let ops = &graph.nodes[node].ops;
    ops.admits(Some(zone)) && ops.copy.is_none_or(|k| k == c)
}

/// The free storage slots an experiment of `zone` may use: any, with no zone; its zone's, with no
/// table; with a table, the most that one open copy offers (0 when every copy is full).
pub(super) fn room(graph: &Graph, slots: &Slots, cells: &Cells, zone: Option<&str>) -> usize {
    let Some(z) = zone else { return usize::MAX };
    let Some(t) = cells.table(z) else { return slots.free_where(|n| graph.nodes[n].ops.admits(Some(z))) };
    cells.copies(t).filter(|&c| cells.open(t, c)).map(|c| slots.free_where(|n| in_copy(graph, n, z, c))).max().unwrap_or(0)
}
