//! A copy of a run's core onto another port (`Core::fork`), and the port a snapshot keeps its
//! copy on while nothing runs it ([`Detached`]).

use super::super::state::{demand, Core, Ground};
use crate::paths::Busy;
use crate::scheduler::Session;
use crate::transport::{Clock, Completion, Devices, Operation, Settled, Ticket};
use rand::RngCore;

/// The transport and the clock a copy runs on.
pub(super) type Port<'b> = (&'b mut dyn Devices, &'b mut dyn Clock);

impl Core<'_> {
    /// Every bit of this run's state, copied, on `ground` and `port`, under `session`. The struct
    /// literal names every field, so a field added to `Core` does not compile until it is copied
    /// here too: a snapshot cannot silently miss state.
    pub(super) fn fork<'b>(&self, ground: Ground<'b>, port: Port<'b>, session: Box<dyn Session>) -> Core<'b> {
        let ((devices, clock), s) = (port, self);
        Core {
            graph: ground.graph, params: ground.params, seed: s.seed, week: ground.events, demand: demand(ground.events), layout: s.layout.clone(),
            servers: s.servers.clone(), events: s.events.clone(), gate: s.gate.clone(), slots: s.slots.clone(), exps: s.exps.clone(), tracks: s.tracks.clone(),
            homes: s.homes.clone(), parked: s.parked.clone(), record: s.record.clone(), ids: s.ids.clone(), session, rng: s.rng.clone(), fail_rngs: s.fail_rngs.clone(),
            devices, clock, now: s.now, service: s.service.clone(), incumbent: s.incumbent.clone(), begun: s.begun.clone(), to_arrive: s.to_arrive,
            released: s.released.clone(), late: s.late, abandoned: s.abandoned, since: s.since.clone(), armed: s.armed, opening: s.opening.clone(),
            windows: s.windows.clone(), breakdowns: s.breakdowns.clone(), preparations: s.preparations.clone(), shift: s.shift.clone(),
            derived: s.derived.clone(), fills: s.fills.clone(), cells: s.cells.clone(), carry: s.carry.clone(),
        }
    }
}

/// The port of a snapshot's own copy, which never runs: each continuation runs a copy of it on a
/// transport of its own (`Reservations::local`). Zero-sized, so leaking one costs nothing.
pub(super) struct Detached;

impl Detached {
    pub fn port<'b>() -> Port<'b> {
        (Box::leak(Box::new(Detached)), Box::leak(Box::new(Detached)))
    }
}

const NEVER: &str = "a snapshot's own copy never runs: it is continued on a port of its own";

impl Devices for Detached {
    fn submit(&mut self, _op: Operation) -> Ticket {
        unreachable!("{NEVER}")
    }
    fn next_completion(&mut self) -> Option<(Ticket, Settled)> {
        unreachable!("{NEVER}")
    }
    fn next_completion_by(&mut self, _horizon: f64) -> Option<(Ticket, Settled)> {
        unreachable!("{NEVER}")
    }
    fn peek(&mut self, _op: Operation) -> Completion {
        unreachable!("{NEVER}")
    }
    fn fails(&mut self, _node: usize, _rate: f64, _rng: &mut dyn RngCore) -> bool {
        unreachable!("{NEVER}")
    }
    fn mark_down(&mut self, _node: usize, _from: f64, _until: f64) {
        unreachable!("{NEVER}")
    }
    fn calendar(&self) -> &Busy {
        unreachable!("{NEVER}")
    }
}

impl Clock for Detached {
    fn now(&self) -> f64 {
        unreachable!("{NEVER}")
    }
    fn advance_to(&mut self, _t: f64) {
        unreachable!("{NEVER}")
    }
}
