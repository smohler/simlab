//! The `local` transport: the reservation calendar, in process, on the virtual
//! clock. The null implementation of [`Devices`] — it must be the arithmetic
//! `paths::visit` already does, and nothing else.
//!
//! It exists so the port has a second implementation's worth of pressure on it
//! *before* `cloud` arrives: a trait with one implementation is shaped by that
//! implementation. Here the shape is forced the other way — `Local` is not
//! allowed to add anything, because every field it added would be something
//! `cloud` had to fake.

use super::{Completion, Devices, Operation, Settled, Ticket};
use crate::paths::Busy;
use rand::{Rng, RngCore};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// A future event: one outstanding operation, keyed on departure. `Ord` is reversed so
/// the max-heap pops the earliest, and ties break on ticket so same-instant departures
/// settle in submission order rather than by heap layout.
#[derive(Clone)]
struct Booked {
    departure: f64,
    ticket: Ticket,
    settled: Settled,
}

impl Ord for Booked {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .departure
            .total_cmp(&self.departure)
            .then_with(|| other.ticket.cmp(&self.ticket))
    }
}

impl PartialOrd for Booked {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Key only: `Settled` is not comparable.
impl PartialEq for Booked {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Booked {}

/// Borrows the calendar rather than owning it: the walk builds one `Busy` per
/// simulation run and threads it through `engine`, and moving that ownership here
/// would change who reports `booked_minutes` at the end.
pub struct Local<'a> {
    busy: &'a mut Busy,
    /// Submitted, not yet settled. Holds at most one until E3 interleaves.
    pending: BinaryHeap<Booked>,
    issued: u64,
}

impl<'a> Local<'a> {
    pub fn new(busy: &'a mut Busy) -> Self {
        Self { busy, pending: BinaryHeap::new(), issued: 0 }
    }
}

/// A `Local`'s whole state, owned: the calendar, the answers still due and the ticket counter.
/// What a snapshot of a run keeps of its transport (`Devices::reservations`).
#[derive(Clone)]
pub struct Reservations {
    busy: Busy,
    pending: BinaryHeap<Booked>,
    issued: u64,
}

impl Reservations {
    /// A `Local` that carries on from these: it answers what was due, and tickets go on from
    /// the last one issued. The answers move into it; the calendar stays here, borrowed.
    pub fn local(&mut self) -> Local<'_> {
        let pending = std::mem::take(&mut self.pending);
        Local { busy: &mut self.busy, pending, issued: self.issued }
    }
}

impl Devices for Local<'_> {
    /// `dispatch`'s former body: reserve at submission, so the instrument is held from
    /// handover. Only the answer is deferred.
    fn submit(&mut self, op: Operation) -> Ticket {
        let done = self.busy.reserve(op.node, op.transit, op.duration, op.earliest_start);
        let done = Completion::from_tuple(done);
        self.issued += 1;
        let ticket = Ticket(self.issued);
        let entry = Booked { departure: done.departure, ticket, settled: Settled::Done(done) };
        self.pending.push(entry);
        ticket
    }

    /// Earliest departure first. Never `Refused`: `Local` draws failures in `fails`.
    fn next_completion(&mut self) -> Option<(Ticket, Settled)> {
        self.pending.pop().map(|entry| (entry.ticket, entry.settled))
    }

    /// The heap's minimum, if it departs by `horizon`. Every `Local` answer is known at
    /// submission, so nothing unanswered can ever settle earlier than what is popped.
    fn next_completion_by(&mut self, horizon: f64) -> Option<(Ticket, Settled)> {
        let due = self.pending.peek()?.departure <= horizon;
        if due { self.next_completion() } else { None }
    }

    fn peek(&mut self, op: Operation) -> Completion {
        let t = self.busy.peek(op.node, op.transit, op.duration, op.earliest_start);
        Completion::from_tuple(t)
    }

    fn fails(&mut self, _node: usize, rate: f64, rng: &mut dyn RngCore) -> bool {
        rng.r#gen_bool(rate)
    }

    fn mark_down(&mut self, node: usize, from: f64, until: f64) {
        // `book` merges on overlap, so this is safe against an existing
        // reservation — the note that used to live in `maybe_reroute`.
        self.busy.book(node, from, until);
    }

    fn calendar(&self) -> &Busy {
        self.busy
    }

    fn reservations(&self) -> Option<Reservations> {
        Some(Reservations { busy: self.busy.clone(), pending: self.pending.clone(), issued: self.issued })
    }
}

#[cfg(test)]
#[path = "localtests.rs"]
mod tests;
