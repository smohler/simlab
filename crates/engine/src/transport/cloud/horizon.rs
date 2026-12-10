//! `next_completion_by` for `Cloud` (rebuild slice 0): the order `Local` would answer in,
//! recovered from a fleet that answers in whatever order its devices finish.
//!
//! `Local` knows every answer at submission and pops the least `(departure, ticket)`. The
//! fleet does not, so an answer in hand is HELD until no task still on the wire could
//! settle before it. The bound is `predicted_end = earliest_start + transit + duration`:
//! `stamps::completion` builds `departure = arrival + idle + reported work` with idle
//! clamped at 0, so a device that works the told duration can never report less. Under
//! that fleet the order is Local's exactly, which is what keeps S-64's equivalence.
//!
//! The `Wire` half (which answer is earliest, may it go yet) is pure bookkeeping and is
//! tested without a socket in `horizontests.rs`; the `Cloud` half is the poll loop.

use super::{Held, Next, Wire};
use crate::transport::cloud::{Cloud, POLL};
use crate::transport::{Operation, Settled, Ticket, non_visit};
use std::ops::ControlFlow;

/// When a held answer settles: a device's departure, or the departure the walk records
/// for a non-visit (`non_visit` for a refusal, `nothing` for a broken wire).
fn held_at(h: &Held) -> f64 {
    match &h.answer {
        Ok(Settled::Done(done)) => done.departure,
        Ok(Settled::Refused(_)) => non_visit(h.op).departure,
        Err(_) => h.op.earliest_start,
    }
}

/// When a parked answer settles. Only a latched run's `Done` placeholder is ever parked;
/// a refusal would have no operation to time it by, so it goes first.
fn parked_at(settled: &Settled) -> f64 {
    match settled {
        Settled::Done(done) => done.departure,
        Settled::Refused(_) => f64::NEG_INFINITY,
    }
}

/// The least departure a device that works the told duration can report.
fn predicted_end(op: Operation) -> f64 {
    op.earliest_start + op.transit + op.duration
}

/// `(time, ticket)` order: earlier first, submission order on a tie.
fn before(a: (f64, Ticket), b: (f64, Ticket)) -> bool {
    a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).is_lt()
}

/// The least `(time, ticket)` of `items`, with its index.
fn least(items: impl Iterator<Item = (f64, Ticket)>) -> Option<(usize, (f64, Ticket))> {
    items.enumerate().reduce(|best, next| if before(next.1, best.1) { next } else { best })
}

impl Wire {
    /// Take every answered task off the wire and hold it. `answered` holds indices into
    /// the outstanding set as one poll round saw it, so they are removed highest first.
    pub(crate) fn hold(&mut self, mut answered: Vec<(usize, Result<Settled, String>)>) {
        answered.sort_by_key(|&(i, _)| std::cmp::Reverse(i));
        for (i, answer) in answered {
            let task = self.tasks.remove(i);
            self.held.push(Held { ticket: task.ticket, answer, op: task.op });
        }
    }

    /// The earliest answer in hand, parked or held, and whether it may go: only when no
    /// task still on the wire could settle before it, and only by `horizon`.
    pub(crate) fn next_by(&self, horizon: f64) -> Next {
        let parked = least(self.answered.iter().map(|(t, s)| (parked_at(s), *t)));
        let held = least(self.held.iter().map(|h| (held_at(h), h.ticket)));
        let pending = least(self.tasks.iter().map(|t| (predicted_end(t.op), t.ticket))).map(|p| p.1);
        let answer = match (parked, held) {
            (Some(p), Some(h)) if before(h.1, p.1) => Some((Next::Held(h.0), h.1)),
            (Some(p), _) => Some((Next::Parked(p.0), p.1)),
            (None, h) => h.map(|h| (Next::Held(h.0), h.1)),
        };
        decide(answer, pending, horizon)
    }

    pub(crate) fn take_parked(&mut self, i: usize) -> (Ticket, Settled) {
        self.answered.remove(i)
    }

    pub(crate) fn take_held(&mut self, i: usize) -> Held {
        self.held.remove(i)
    }
}

/// The horizon contract on the earliest answer in hand and the earliest task still out.
fn decide(answer: Option<(Next, (f64, Ticket))>, pending: Option<(f64, Ticket)>, horizon: f64) -> Next {
    match (answer, pending) {
        (Some((next, at)), u) if u.is_none_or(|u| before(at, u)) => {
            if at.0 <= horizon { next } else { Next::Nothing }
        }
        (_, Some(u)) if u.0 <= horizon => Next::Wait,
        _ => Next::Nothing,
    }
}

impl Cloud {
    /// Post the round, then poll until the earliest answer may go or nothing can settle by
    /// `horizon`. Sleeps between rounds, as `next_completion` does.
    pub(in super::super) fn settle_by(&mut self, horizon: f64) -> Option<(Ticket, Settled)> {
        self.flush();
        loop {
            self.gather();
            if let ControlFlow::Break(answer) = self.step(horizon) {
                return answer;
            }
            std::thread::sleep(POLL);
        }
    }

    /// One decision on what the last poll left in hand: `Continue` means poll again.
    fn step(&mut self, horizon: f64) -> ControlFlow<Option<(Ticket, Settled)>> {
        match self.wire.next_by(horizon) {
            Next::Parked(i) => ControlFlow::Break(Some(self.wire.take_parked(i))),
            Next::Held(i) => {
                let held = self.wire.take_held(i);
                ControlFlow::Break(Some(self.deliver(held)))
            }
            Next::Wait => ControlFlow::Continue(()),
            Next::Nothing => ControlFlow::Break(None),
        }
    }

    /// One poll of every outstanding task; every answer (or expiry) is held, none handed over.
    fn gather(&mut self) {
        let mut answered = Vec::new();
        for (i, (id, op)) in self.wire.round().into_iter().enumerate() {
            if let Some(answer) = self.poll(&id, op).or_else(|| self.wire.expired(i)) {
                answered.push((i, answer));
            }
        }
        self.wire.hold(answered);
    }
}

#[cfg(test)]
#[path = "horizontests.rs"]
mod tests;
