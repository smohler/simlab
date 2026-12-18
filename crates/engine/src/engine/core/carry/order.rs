//! The CARRIER ORDER: when free units on shift can take two or more of the waiting moves, the
//! rule chooses which goes first (`Session::carry`), among those moves, oldest first; the free
//! unit nearest its pickup takes it, and the rule is asked again while two or more remain. With
//! one takeable move there is nothing to choose and the rule is not asked. The default answer,
//! the oldest, is the order the engine kept before a rule could choose, so a rule that does not
//! state one runs as before.
//!
//! The units as a rule sees them (`LabState::carriers`, `CarrierView`) are built here too.

use super::super::entry::NodeId;
use super::super::state::Core;
use super::super::views::LabState;
use super::{Move, Unit};
use crate::scheduler::{CarrierView, CarryCtx, MoveView};

/// A waiting move as a rule sees it.
pub(super) fn view(m: &Move) -> MoveView {
    let j = m.job;
    MoveView { exp: j.exp, step: j.step, visit: j.visit, plate: j.plate, plates: j.plates, from: j.from, to: m.node, loaded: m.loaded, minutes: m.minutes, asked: m.asked }
}

impl Core<'_> {
    /// The waiting move free units take next: none, the only one a free unit can take, or the
    /// rule's choice among several (an index into `pending`).
    pub(super) fn next_move(&self) -> Option<usize> {
        if self.carry.units.iter().all(|u| u.busy.is_some()) {
            return None;
        }
        let able: Vec<usize> = (0..self.carry.pending.len()).filter(|&i| self.free_unit(&self.carry.pending[i]).is_some()).collect();
        match able.len() {
            0 | 1 => able.first().copied(),
            _ => Some(able[self.carry_pick(&able)]),
        }
    }

    /// The rule's pick among the moves `able` (indices into `pending`, oldest first).
    fn carry_pick(&self, able: &[usize]) -> usize {
        let moves: Vec<MoveView> = able.iter().map(|&i| view(&self.carry.pending[i])).collect();
        let carriers = self.carrier_views();
        let lab = LabState { graph: self.graph, servers: &self.servers, layout: &self.layout, carriers: &carriers };
        let k = self.session.carry(&CarryCtx { now: self.now, moves: &moves, exps: &self.exps, lab: &lab });
        assert!(k < moves.len(), "the rule picked move {k} of {} waiting for a carrier", moves.len());
        k
    }

    /// Every unit as a rule sees it; none on a lab without carriers.
    pub(in super::super) fn carrier_views(&self) -> Vec<CarrierView> {
        let holding = |i: usize| self.carry.door.values().flatten().any(|d| d.1 == i);
        let view = |(i, u): (usize, &Unit)| CarrierView { pool: u.pool, at: trip_end(u), free: u.busy.is_none(), holding: holding(i), arrives: u.arrives, load: u.load };
        self.carry.units.iter().enumerate().map(view).collect()
    }
}

/// Where `u` stands, or where its trip ends while it travels.
fn trip_end(u: &Unit) -> NodeId {
    match (u.arrives, u.load) {
        (Some(_), Some(m)) => m.to,
        _ => u.at,
    }
}
