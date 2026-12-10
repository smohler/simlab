//! `Cloud` as a [`Devices`] implementation (S-41c) — the walk holding this cannot
//! tell it from `Local`, which is the whole point of the port.
//!
//! **Where a wire error surfaces.** `submit` returns a `Ticket` and cannot
//! fail, while `post_batch` and `poll` both can. The answer is not a synthesized
//! timing: the FIRST error is LATCHED here and `fidelity` returns it in place of
//! the `Results`, so the run ends rather than reporting numbers a device never
//! produced. Once latched, no further HTTP is attempted — a refused connection per
//! remaining visit is a slow way to arrive at the same error — and the placeholder
//! completions that keep the walk's types satisfied reach no report at all.
//!
//! Two methods answer from the host's own calendar rather than the wire, and both
//! are contract, not shortcut:
//!
//! - `peek` does not hold the instrument, and net's task vocabulary has no
//!   non-holding operation to ask for. The host's prediction IS the answer, and
//!   `Devices::calendar`'s doc already says so: under `cloud` the calendar is what
//!   the host BELIEVES, and its disagreement with the fleet is the measurement.
//! - `fails` never draws: the DEVICE does, from its own `FAIL_RATE` and its own
//!   `SEED` (behavior 3, S-55..S-58), and says so by refusing a task. `refused()`
//!   is how that reaches the walk (S-62), which answers it through `pick_reroute`
//!   like any other failure — a container reports its own failure and never picks
//!   its own replacement.
//!
//! A refusal is therefore NOT a wire error and does not latch: `FAIL_RATE` is what
//! asked the fleet for it, so the run continues and the response is `paths/`'s.

use super::wire::Held;
use super::{Cloud, POLL};
use crate::paths::Busy;
use crate::transport::{progress, Completion, Devices, Operation, Settled, Ticket};
use rand::RngCore;

/// The minutes a device says it WORKED: `[arrival + idle, departure)`, the same span
/// `Busy::reserve` books locally. `None` when the answer is not work — a refusal, or the
/// placeholder a latched run hands back — because a calendar the 30 schedulers rank on
/// must not show minutes no device spent.
fn work_window(settled: &Settled) -> Option<(f64, f64)> {
    match settled {
        Settled::Done(d) if d.departure > d.arrival + d.idle => {
            Some((d.arrival + d.idle, d.departure))
        }
        _ => None,
    }
}

/// The zero-cost visit a latched run hands the walk: deliberately empty rather than
/// plausible, because it exists to satisfy the type and `fidelity` discards the whole
/// `Results` around it.
fn nothing(op: Operation) -> Completion {
    Completion { arrival: op.earliest_start, departure: op.earliest_start, idle: 0.0 }
}

impl Cloud {
    /// How many tasks the fleet is holding with no answer yet. The transport does not
    /// CAP this — per-device depth stays 1 only because the 30 schedulers decline to
    /// double-book a node, and that is a scheduling property to assert, not a wire one
    /// to enforce.
    pub fn outstanding(&self) -> usize {
        self.wire.outstanding()
    }

    /// How many visits a DEVICE actually performed (S-126). Read against the run's own
    /// visit count, because the interesting figure is the SHARE: a trash visit is still
    /// answered from the host's calendar, and every metric averages over all of them.
    pub fn performed(&self) -> usize {
        self.wire.performed
    }

    /// How many operations the host stopped waiting for (S-146). Read against
    /// `submitted()`: a run where most tasks ended this way is not a measurement of a
    /// fleet, however plausible its metrics look, and the summary has to say so.
    pub fn timed_out(&self) -> usize {
        self.wire.timed_out
    }

    /// One poll of every outstanding task, earliest-submitted first. The first answer
    /// wins the round; a task past its own patience is a lost device (S-39). The
    /// operation rides back out because the answer alone does not say which node it is.
    fn sweep(&mut self) -> Option<(Ticket, Result<Settled, String>, Operation)> {
        for (i, (id, op)) in self.wire.round().into_iter().enumerate() {
            if let Some(answer) = self.poll(&id, op).or_else(|| self.wire.expired(i)) {
                return Some((self.wire.settle(i), answer, op));
            }
        }
        None
    }

    /// Poll rounds until some task answers, sleeping between them so a 216-device fleet
    /// is not a status storm. `None` only when the wire is empty.
    fn answered(&mut self) -> Option<(Ticket, Result<Settled, String>, Operation)> {
        while self.wire.outstanding() > 0 {
            if let Some(found) = self.sweep() {
                return Some(found);
            }
            std::thread::sleep(POLL);
        }
        None
    }

    /// What the walk is told. Work passes through untouched; the other two answers are
    /// remembered here, and neither is a visit.
    ///
    /// A refusal is a device reporting "I failed" (S-62): remember WHICH instrument, for
    /// the `refused()` question the walk asks straight after every visit. The run does NOT
    /// end — `fail_rate` is what asked the fleet for this — and the response is `paths/`'s:
    /// downtime, `pick_reroute`, a retry. The device's own reason reaches no record;
    /// S-67's tap is where a per-operation one belongs. `Err` is the wire failing, which
    /// latches and ends the run.
    ///
    /// The one `Ok(work)` arm is also the only place a visit is known to have been
    /// PERFORMED by a device, so that is where it is counted (S-126). A refusal, a device
    /// past its patience (`Wire::expired`, also a refusal) and a latched run's parked
    /// placeholder all reach the walk without any device having worked.
    fn received(&mut self, answer: Result<Settled, String>, op: Operation) -> Settled {
        match answer {
            Ok(Settled::Refused(why)) => {
                self.latch.refused = Some(op.node);
                Settled::Refused(why)
            }
            Ok(work) => {
                self.wire.performed += 1;
                work
            }
            Err(why) => {
                self.latch.error.get_or_insert(why);
                Settled::Done(nothing(op))
            }
        }
    }

    /// Put the buffered round on the wire (S-181), if there is one and the run is still alive.
    /// Called at the top of `next_completion` because that is the first moment the walk needs
    /// an answer — every submission site hands over a whole round first (`paths/batch.rs:48`
    /// and `:122`), so the batch is one round, not one run.
    ///
    /// A failed flush latches like any wire error, and STRANDS the round: those tasks were
    /// tracked at submit, before anything was posted, so the queue may never have heard of
    /// them and polling would be a doomed GET each. They come back as the same zero-cost
    /// placeholder a refused submit always produced, and the latched error is the run's outcome.
    pub(super) fn flush(&mut self) {
        let round = self.outbox.take();
        if round.is_empty() {
            return;
        }
        let posted = match self.latch.error.clone() {
            Some(latched) => Err(latched),
            None => self.post_batch(&round),
        };
        if let Err(why) = posted {
            self.latch.error.get_or_insert(why);
            self.wire.strand(|op| Settled::Done(nothing(op)));
        }
    }

    /// Hand one polled answer to the walk: `received`, then the device's work window into
    /// the calendar, then the live view. `next_completion`'s tail, moved verbatim into a
    /// method in rebuild slice 0 so `next_completion_by` hands over answers the same way.
    pub(super) fn deliver(&mut self, held: Held) -> (Ticket, Settled) {
        let settled = self.received(held.answer, held.op);
        if let Some((from, to)) = work_window(&settled) {
            self.busy.book(held.op.node, from, to);
        }
        progress::settled(held.op, &settled);
        (held.ticket, settled)
    }

    /// The wire error that ended the run, if one did. `fidelity::run` reads this
    /// AFTER the engine returns: a `Results` built over a broken fleet is not a
    /// smaller measurement, it is a wrong one.
    pub fn failure(&self) -> Option<&str> {
        self.latch.error.as_deref()
    }
}

impl Devices for Cloud {
    /// A receipt and nothing else (S-97, S-181): the task is BUILT and held for the round, and
    /// the round leaves as one `POST /tasks/submit/batch` at the next `next_completion` — which
    /// is where the walk starts waiting anyway. The answer arrives through `next_completion`
    /// whenever the device produces one, so as many tasks are outstanding as the schedulers
    /// hand over.
    ///
    /// An unknown node still fails HERE, because `defer` resolves the instrument before it
    /// buffers anything: a round must not fail at flush over one operation nobody could place.
    ///
    /// The instrument is NOT booked here, and that is the one place `Cloud` must differ
    /// from `Local`: only the device's own stamps say when it worked, and booking a
    /// prediction at submission would put minutes in the calendar no device spent. Per-
    /// device depth stays 1 because the 30 schedulers decline to double-book a node —
    /// asserted, not enforced here.
    fn submit(&mut self, op: Operation) -> Ticket {
        let queued = match self.latch.error.clone() {
            Some(latched) => Err(latched),
            None => self.defer(op),
        };
        match queued {
            Ok(task_id) => {
                let patience = self.patience_for(op);
                progress::submitted(op);
                self.wire.track(task_id, op, patience)
            }
            Err(why) => {
                self.latch.error.get_or_insert(why);
                self.wire.park(Settled::Done(nothing(op)))
            }
        }
    }

    /// Whichever task answers first, not the caller's. Polls the whole outstanding set
    /// each round and sleeps between rounds, so a 216-device fleet is not a status storm.
    ///
    /// The fleet's own stamps become the visit, and the host books what it was TOLD — not
    /// what it predicted — so the next dot ranks against the truth. What is booked is
    /// `[arrival + idle, departure)`: the device's own WORK window, the same span
    /// `Busy::reserve` books locally. It used to be `[arrival, departure)`, which swallowed
    /// the queueing wait — minutes the device demonstrably was not working on this dot, and
    /// which the 30 schedulers then read as occupied. That is a calendar lying to the ranks
    /// it exists to feed, and it is what made a `cloud` run diverge from `local` even with
    /// an identical fleet (S-64).
    fn next_completion(&mut self) -> Option<(Ticket, Settled)> {
        self.flush();
        if let Some(parked) = self.wire.take_answered() {
            return Some(parked);
        }
        if let Some(held) = self.wire.take_held_first() {
            return Some(self.deliver(held));
        }
        let (ticket, answer, op) = self.answered()?;
        Some(self.deliver(Held { ticket, answer, op }))
    }

    /// `horizon.rs`: answers held until no task still on the wire could settle first.
    fn next_completion_by(&mut self, horizon: f64) -> Option<(Ticket, Settled)> {
        Self::settle_by(self, horizon)
    }

    fn peek(&mut self, op: Operation) -> Completion {
        Completion::from_tuple(self.busy.peek(op.node, op.transit, op.duration, op.earliest_start))
    }

    /// Never true, under `cloud`: the DEVICE draws now (behavior 3, S-55..S-58), from
    /// its own `FAIL_RATE` and its own `SEED`, and says so by refusing a task. Deciding
    /// here as well would fail one facility from two generators.
    ///
    /// The draw is still SPENT, and that is not a leftover (S-64). The walk's rng stream
    /// is the model's — which experiment, which node, which duration — and only the
    /// ANSWER is the transport's. `Local` spends one `u64` here per reroutable visit
    /// (`gen_bool` draws even at `rate = 0`), so a `Cloud` that skipped it would shift
    /// every node pick and duration after the first visit, and `local` against `cloud`
    /// at one seed would be incomparable by construction. Spending it aligns the two at
    /// `--fail-rate 0`, which is exactly the equivalence `tests/equivalence` asserts.
    /// (Not at `rate = 1.0`, where `gen_bool` short-circuits and draws nothing — above 0
    /// the streams diverge anyway, because the real draw is the container's.)
    fn fails(&mut self, _node: usize, _rate: f64, rng: &mut dyn RngCore) -> bool {
        let _ = rng.next_u64();
        false
    }

    fn refused(&mut self) -> Option<usize> {
        self.latch.refused.take()
    }

    fn mark_down(&mut self, node: usize, from: f64, until: f64) {
        self.busy.book(node, from, until);
    }

    fn calendar(&self) -> &Busy {
        &self.busy
    }
}

#[cfg(test)]
#[path = "cloudporttests.rs"]
mod tests;
