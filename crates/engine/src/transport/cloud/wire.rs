//! The outstanding set: who is on the wire, and who has already answered.
//!
//! Split out of `cloudport.rs` at S-97 — moved verbatim, nothing renamed. That file
//! holds `Cloud`'s side of the [`Devices`] port, which is HTTP plus the host's calendar;
//! this is bookkeeping with no opinion about either, and keeping the ticket counter next
//! to the set it numbers is what stops two visits sharing one ticket.

use super::stamps::lost;
use crate::transport::{Operation, Settled, Ticket};
use shared::task_queue::TaskAssignment as QueuedTask;
use std::time::{Duration, Instant};

/// What the run remembers between calls: the first wire error (latched, so the run is over) and
/// the node whose device refused the last `dispatch`, until `refused()` takes it.
#[derive(Default)]
pub(crate) struct Latch {
    pub(crate) error: Option<String>,
    pub(crate) refused: Option<usize>,
}

/// One task built and not yet posted, with the node it is for — the node is what the latency
/// ledger charges, and the assignment does not carry an index.
pub(crate) type Outbound = (usize, QueuedTask);

/// The round waiting to go out (S-181). `submit` mints the assignment and leaves it here; the
/// whole round becomes one request at the next `next_completion`, which is where the walk starts
/// waiting anyway (`paths/batch.rs:48,122` submit every operation of a round before they
/// collect). Behavior 2's input is a LIST, and one POST per operation is how the list never
/// reached the queue.
///
/// Separate from [`Wire`] because a task here is NOT on the wire: nothing polls for it, and it
/// has no ticket, no deadline and no answer.
#[derive(Default)]
pub(crate) struct Outbox(Vec<Outbound>);

impl Outbox {
    /// Hold a built task back until the round is flushed.
    pub(crate) fn defer(&mut self, node: usize, task: QueuedTask) {
        self.0.push((node, task));
    }

    /// The round, taken. Empty afterwards, so a `next_completion` that runs twice does not
    /// post twice.
    pub(crate) fn take(&mut self) -> Vec<Outbound> {
        std::mem::take(&mut self.0)
    }
}

/// One task on the wire: the ticket that names it, what was asked for, and when the
/// host stops waiting. Per-task, so many can be outstanding at once (S-97).
struct Outstanding {
    ticket: Ticket,
    task_id: String,
    op: Operation,
    deadline: Instant,
    patience: Duration,
}

/// An answer polled off the wire but not yet handed to the walk. Held RAW: `received`,
/// which remembers a refusal for `refused()`, runs only when it is handed over, or the
/// walk would be told about the wrong instrument.
pub(crate) struct Held {
    pub(crate) ticket: Ticket,
    pub(crate) answer: Result<Settled, String>,
    pub(crate) op: Operation,
}

/// What `next_completion_by` does next: hand over a parked or held answer (by index),
/// poll again, or report that nothing can settle by the horizon.
pub(crate) enum Next {
    Parked(usize),
    Held(usize),
    Wait,
    Nothing,
}

/// The ticket counter: one number per visit, never reused.
#[derive(Default)]
struct Tickets(u64);

impl Tickets {
    fn next(&mut self) -> Ticket {
        self.0 += 1;
        Ticket(self.0)
    }
}

/// Who is on the wire, and who has already answered. A type of its own rather than
/// three fields on `Cloud`: this is bookkeeping with no opinion about HTTP, and keeping
/// the ticket counter next to the set it numbers is what stops two visits sharing one.
///
/// `issued` is NOT `Cloud::submitted`: that counts what reached the wire, and an unknown
/// node never posts.
#[derive(Default)]
pub(crate) struct Wire {
    tasks: Vec<Outstanding>,
    /// Answers that needed no device — a latched error's placeholder — waiting for the
    /// `next_completion` that names their ticket.
    answered: Vec<(Ticket, Settled)>,
    /// Answers polled off the wire and not yet handed over (rebuild slice 0), so
    /// `next_completion_by` can hand them out in `(departure, ticket)` order.
    held: Vec<Held>,
    issued: Tickets,
    /// Visits a DEVICE performed: one per `Settled::Done` off the wire (S-126). Not
    /// `issued` and not `Cloud::submitted` — a refusal, a device past its patience and a
    /// latched error's placeholder are all submitted, and none of the three is work.
    pub(crate) performed: usize,
    /// Tasks the host stopped waiting for (S-146). Counted HERE and nowhere downstream
    /// because `expired` hands the walk a `Settled::Refused`, indistinguishable from the
    /// refusal a device reports when its own `FAIL_RATE` told it to fail — so this is the
    /// last point at which "nobody answered" is still separable from "a device declined".
    pub(crate) timed_out: usize,
}

impl Wire {
    // `performed` and `timed_out` are plain fields (the visits a device did, and the tasks nobody
    // answered): read and bumped where they are decided, so no method of this type is theirs alone.
    pub(crate) fn outstanding(&self) -> usize {
        self.tasks.len()
    }

    /// The ticket of task `i`, removed from the set. Called once an answer for it is in
    /// hand, so a settled task cannot be polled again.
    pub(crate) fn settle(&mut self, i: usize) -> Ticket {
        self.tasks.remove(i).ticket
    }

    /// An answer that needed no device, if one is parked. Drained before any polling:
    /// a latched error's placeholder is already the run's outcome.
    pub(crate) fn take_answered(&mut self) -> Option<(Ticket, Settled)> {
        (!self.answered.is_empty()).then(|| self.answered.remove(0))
    }

    /// A held answer, if `next_completion_by` left one: `next_completion` drains these
    /// before polling, so mixing the two methods loses no answer. Empty unless `_by` ran.
    pub(crate) fn take_held_first(&mut self) -> Option<Held> {
        (!self.held.is_empty()).then(|| self.held.remove(0))
    }

    /// Remember a posted task under a fresh ticket. `patience` is fixed here, at
    /// submission: a task the fleet is slow to schedule must not inherit the wait of
    /// whatever was submitted alongside it.
    pub(crate) fn track(&mut self, task_id: String, op: Operation, patience: Duration) -> Ticket {
        let ticket = self.issued.next();
        let deadline = Instant::now() + patience;
        self.tasks.push(Outstanding { ticket, task_id, op, deadline, patience });
        ticket
    }

    /// Park an answer that never needed a device, under its own ticket.
    pub(crate) fn park(&mut self, settled: Settled) -> Ticket {
        let ticket = self.issued.next();
        self.answered.push((ticket, settled));
        ticket
    }

    /// Every outstanding task, off the wire and answered with `nothing` (S-181). Called when a
    /// submission FAILS: the tasks were tracked before the round was posted, so without this
    /// the host would poll for tasks the queue may never have received — a doomed GET each, on
    /// a wire whose first error is already the run's outcome.
    pub(crate) fn strand(&mut self, nothing: impl Fn(Operation) -> Settled) {
        let stranded: Vec<(Ticket, Settled)> =
            self.tasks.drain(..).map(|t| (t.ticket, nothing(t.op))).collect();
        self.answered.extend(stranded);
    }

    /// What the next poll round should ask about: task id and operation, in submission
    /// order. Cloned because polling borrows `Cloud` mutably.
    pub(crate) fn round(&self) -> Vec<(String, Operation)> {
        self.tasks.iter().map(|t| (t.task_id.clone(), t.op)).collect()
    }

    /// `Some` once task `i` has outlived its own patience, so a silent device becomes an
    /// answer (S-39) rather than being polled forever.
    ///
    /// A REFUSAL, not a wire error (S-98): silence is the device's own failure to report,
    /// which the facility answers with downtime and a reroute like any other — and unlike
    /// a broken wire, which says nothing about one instrument and ends the run. The task
    /// leaves the outstanding set here, so an answer that arrives afterwards is orphaned;
    /// the walk has already sent the work somewhere else.
    ///
    /// `&mut` since S-146, purely to keep the tally: laundering silence into a refusal is
    /// what let a run whose devices answered nothing report a facility full of failures.
    pub(crate) fn expired(&mut self, i: usize) -> Option<Result<Settled, String>> {
        let task = &self.tasks[i];
        if Instant::now() < task.deadline {
            return None;
        }
        let gave_up = lost(&task.task_id, task.op, task.patience);
        self.timed_out += 1;
        Some(Ok(Settled::Refused(gave_up)))
    }
}

#[path = "horizon.rs"]
mod horizon;
