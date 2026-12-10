//! Two transports for the core's tests, besides `Local`.
//!
//! [`Fleet`] stands in for the cloud fleet without a socket. Like `Cloud` it books nothing at
//! submission (only a device's own stamps say when it worked, booked when the answer is handed
//! over) and answers as an honest device that works the told duration: arrival at
//! `earliest_start + transit`, departure `duration` later. Unlike `Local`, which reserves on its
//! calendar and pops a heap, it learns its answers by POLLING every outstanding task each call,
//! as `Cloud` polls its outstanding set, newest first into a plain list, and hands over the least
//! `(departure, ticket)` it holds once that is by the horizon: the `next_completion_by` contract.
//! It can REFUSE chosen tasks, the way a device that drew a failure says so (S-62); a refusal
//! answers at the task's own start.
//!
//! [`Failing`] is `Local` with a scripted failure draw: the n-th dispatch at an instrument fails.

use simlab::paths::Busy;
use simlab::transport::{Completion, Devices, Local, Operation, Settled, Ticket};
use rand::RngCore;

/// The stand-in's state and logic. `refuse` lists `(node, n)`: refuse the n-th task (1-based) at `node`.
struct Stand {
    busy: Busy,
    outstanding: Vec<(Ticket, Operation)>,
    held: Vec<(Ticket, f64, Operation)>,
    issued: u64,
    refuse: Vec<(usize, usize)>,
    seen: Vec<usize>,
    doomed: Vec<Ticket>,
    refused: Option<usize>,
    /// Every answer handed over, in hand-over order.
    handed: Vec<Ticket>,
}

impl Stand {
    fn new(nodes: usize, refuse: Vec<(usize, usize)>) -> Self {
        let (busy, seen) = (Busy::new(nodes), vec![0; nodes]);
        Self { busy, outstanding: Vec::new(), held: Vec::new(), issued: 0, refuse, seen, doomed: Vec::new(), refused: None, handed: Vec::new() }
    }

    /// The held answer to hand over next: the least `(departure, ticket)`.
    fn first(&self) -> Option<usize> {
        let key = |&(t, d, _): &(Ticket, f64, Operation)| (d, t);
        (0..self.held.len()).min_by(|&a, &b| key(&self.held[a]).partial_cmp(&key(&self.held[b])).expect("finite"))
    }

    /// Poll every unanswered task, newest first.
    fn poll(&mut self) {
        while let Some((ticket, op)) = self.outstanding.pop() {
            let dep = if self.doomed.contains(&ticket) { op.earliest_start + op.transit } else { end(&op) };
            self.held.push((ticket, dep, op));
        }
    }

    fn hand_over(&mut self, i: usize) -> (Ticket, Settled) {
        let (ticket, dep, op) = self.held.remove(i);
        self.handed.push(ticket);
        if self.doomed.contains(&ticket) {
            self.refused = Some(op.node);
            return (ticket, Settled::Refused("the device refused".into()));
        }
        let arrival = op.earliest_start + op.transit;
        self.busy.book(op.node, arrival, dep);
        (ticket, Settled::Done(Completion { arrival, departure: dep, idle: 0.0 }))
    }
    /// Take `op` as a new outstanding task, refusing it when the script says to.
    fn enqueue(&mut self, op: Operation) -> Ticket {
        self.issued += 1;
        let ticket = Ticket(self.issued);
        self.seen[op.node] += 1;
        if self.refuse.contains(&(op.node, self.seen[op.node])) {
            self.doomed.push(ticket);
        }
        self.outstanding.push((ticket, op));
        ticket
    }

    /// Poll, then hand over the earliest answer if it is by `horizon`.
    fn settle_by(&mut self, horizon: f64) -> Option<(Ticket, Settled)> {
        self.poll();
        let i = self.first()?;
        match self.held[i].1 <= horizon {
            true => Some(self.hand_over(i)),
            false => None,
        }
    }

    fn predicted(&self, op: Operation) -> Completion {
        Completion::from_tuple(self.busy.peek(op.node, op.transit, op.duration, op.earliest_start))
    }

    fn take_refused(&mut self) -> Option<usize> {
        self.refused.take()
    }

    fn book_down(&mut self, node: usize, from: f64, until: f64) {
        self.busy.book(node, from, until);
    }

    fn booked(&self) -> &Busy {
        &self.busy
    }
}

/// The least departure a device that works the told duration can report.
fn end(op: &Operation) -> f64 {
    op.earliest_start + op.transit + op.duration
}

/// The fleet stand-in. `refuse` lists `(node, n)`: refuse the n-th task (1-based) at `node`. A
/// thin front over [`Stand`]: every trait method is one call on the one field, which is what
/// keeps this type cohesive.
pub struct Fleet {
    stand: Stand,
}

impl Fleet {
    pub fn new(nodes: usize, refuse: Vec<(usize, usize)>) -> Self {
        Self { stand: Stand::new(nodes, refuse) }
    }

    /// Every answer handed over, in hand-over order.
    pub fn handed(&self) -> Vec<Ticket> {
        self.stand.handed.clone()
    }
}

impl Devices for Fleet {
    fn submit(&mut self, op: Operation) -> Ticket {
        self.stand.enqueue(op)
    }

    fn next_completion(&mut self) -> Option<(Ticket, Settled)> {
        self.stand.settle_by(f64::INFINITY)
    }

    fn next_completion_by(&mut self, horizon: f64) -> Option<(Ticket, Settled)> {
        self.stand.settle_by(horizon)
    }

    fn peek(&mut self, op: Operation) -> Completion {
        self.stand.predicted(op)
    }

    /// The device draws, and says so by refusing; the host's draw is spent, as `Cloud` spends it.
    fn fails(&mut self, _node: usize, _rate: f64, rng: &mut dyn RngCore) -> bool {
        let _ = rng.next_u64();
        false
    }

    fn refused(&mut self) -> Option<usize> {
        self.stand.take_refused()
    }

    fn mark_down(&mut self, node: usize, from: f64, until: f64) {
        self.stand.book_down(node, from, until);
    }

    fn calendar(&self) -> &Busy {
        self.stand.booked()
    }
}

/// `Local`, whose `n`-th failure draw at `node` (1-based) fails and every other succeeds.
pub struct Failing<'a> {
    pub inner: Local<'a>,
    /// `(node, n, seen)`: the n-th draw at `node` fails; `seen` counts its draws so far.
    script: Vec<(usize, usize, usize)>,
}

impl<'a> Failing<'a> {
    pub fn new(busy: &'a mut Busy, node: usize, nth: usize) -> Self {
        Self::each(busy, vec![(node, nth)])
    }

    /// Several scripted failures: the n-th draw at each listed node fails.
    pub fn each(busy: &'a mut Busy, script: Vec<(usize, usize)>) -> Self {
        Self { inner: Local::new(busy), script: script.into_iter().map(|(n, k)| (n, k, 0)).collect() }
    }
}

impl Devices for Failing<'_> {
    fn submit(&mut self, op: Operation) -> Ticket {
        self.inner.submit(op)
    }

    fn next_completion(&mut self) -> Option<(Ticket, Settled)> {
        self.inner.next_completion()
    }

    fn next_completion_by(&mut self, horizon: f64) -> Option<(Ticket, Settled)> {
        self.inner.next_completion_by(horizon)
    }

    fn peek(&mut self, op: Operation) -> Completion {
        self.inner.peek(op)
    }

    fn fails(&mut self, node: usize, _rate: f64, _rng: &mut dyn RngCore) -> bool {
        let mut fails = false;
        for (n, nth, seen) in self.script.iter_mut().filter(|s| s.0 == node) {
            *seen += 1;
            fails |= *n == node && *seen == *nth;
        }
        fails
    }

    fn mark_down(&mut self, node: usize, from: f64, until: f64) {
        self.inner.mark_down(node, from, until);
    }

    fn calendar(&self) -> &Busy {
        self.inner.calendar()
    }
}
