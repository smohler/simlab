//! Composing submit and complete for one operation ([`settle`]).
//!
//! Split out of `transport/mod.rs` when S-140 pushed it past 250 LOC, and into a SUBFOLDER
//! because `transport/` is at its 16-file ceiling with none of its 7 subfolders used.
//! Re-exported from `transport`, so every `use crate::transport::settle` is unchanged.

use super::{Completion, Devices, Operation, Settled, Ticket};

/// Submit one operation and wait for that operation. A free function, not a method (S-91):
/// the port is submit/complete only. Used where a phase has exactly ONE operation to place,
/// so nothing else can be outstanding when it waits.
/// Anything but `Done` is a [`non_visit`]; `refused()` is asked by the caller, not here.
pub fn settle(devices: &mut dyn Devices, op: Operation) -> Completion {
    let ticket = devices.submit(op);
    match devices.next_completion() {
        Some((got, Settled::Done(done))) if got == ticket => done,
        Some((got, _)) if got != ticket => {
            foreign(got, &format!("a wait for {ticket:?}"));
            non_visit(op)
        }
        _ => non_visit(op),
    }
}

/// A refusal's record, and the placeholder for a batch slot nothing answered: the trip
/// happened, the work did not, so `departure == arrival`. `arrival` is `earliest_start +
/// transit` (S-121), not `earliest_start` flat — that dropped the hop, and a cloud reroute
/// ending in a second refusal printed `Reroute latency: 0.0 min` and a negative discovery cost.
pub fn non_visit(op: Operation) -> Completion {
    let arrival = op.earliest_start + op.transit;
    Completion { arrival, departure: arrival, idle: 0.0 }
}

/// A completion naming a ticket the waiter did not issue. Never silent, and never a visit:
/// this was `settle`'s `_` arm, where a foreign answer became a zero-duration `Completion`
/// reading as an instrument that worked instantly. With more than one operation outstanding
/// that arm is reachable, so it stopped being quiet in the change that reached it (S-140).
fn foreign(got: Ticket, awaited: &str) {
    crate::journal::say(format!(
        "Warning: {got:?} answered {awaited}; the transport settled an operation nobody was \
         waiting on, and no visit is recorded for it"
    ));
}
