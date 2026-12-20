//! The core's INTERNAL event queue (ENGINE_PLAN 1.2): one `BinaryHeap` keyed by
//! `(time, Order, seq)`, earliest first.
//!
//! Device completions are not in this heap: they come from the `Devices` port
//! (`next_completion_by`) and are applied before every internal event of the same instant.
//! Within one instant the internal events then apply in [`Order`] (`Replan`, `Up`, `Breakdown`, `Unloaded`, `Pickup`, `Shelved`, `Arrive`,
//! `Join`, `Deliver`, `Release`, `Expire`, `Crew`, `Carriers`, `Timer`, `Open`) and, inside each group, in the order they were pushed (`seq`). Times compare with
//! `total_cmp`, and `-0.0` is stored as `0.0`, so one instant is one key.
//!
//! The clock only moves forward: an event pushed behind the clock is a bug in the caller
//! (something booked behind the clock), and panics saying so. The floor is the later of the
//! last event popped and the last [`Events::advance`]: the port loop advances it with the clock
//! on every move, a device completion included (rebuild slice 5a2).

use super::entry::{ExpId, Job, NodeId};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// Same-instant order of the internal events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Order {
    Replan,
    Up,
    Breakdown,
    Unloaded,
    Pickup,
    Shelved,
    Arrive,
    Join,
    Deliver,
    Release,
    Expire,
    Crew,
    Carriers,
    Timer,
    Open,
}

/// What happens.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// A rule that re-plans at a failure (`Session::replans`) is handed the run as it stands, before
    /// the work the failure moved is routed again (`failure.rs`, `snapshot::replan`).
    Replan,
    /// A failed instrument's downtime ends.
    Up(NodeId),
    /// An instrument with an `mtbf` breaks down (`ops/breakdown.rs`).
    Breakdown(NodeId),
    /// An instrument's run is unloaded: it ends now (`ops/operators.rs`).
    Unloaded(NodeId),
    /// The operators may take work: one came free (`true`), or their shift opened (`false`).
    Crew(bool),
    /// An experiment's submission time.
    Arrive(ExpId),
    /// A routed job reaches `node`'s queue, after its transit, taking `minutes` there.
    Join { job: Job, node: NodeId, minutes: f64 },
    /// A carrier reaches `node` and takes `exp`'s finished plate `plate` out (`carry/held.rs`).
    Pickup { node: NodeId, exp: ExpId, plate: u16 },
    /// `node`'s arm has put its finished plates into its hotel: it is free (`carry/hotel.rs`).
    Shelved(NodeId),
    /// Carrier unit `unit` brings `job` to `node`, taking `minutes` there; the move was asked
    /// for at `asked` (`carry`).
    Deliver { job: Job, node: NodeId, minutes: f64, unit: usize, asked: f64 },
    /// A carrier's shift opens with moves waiting (`carry`).
    Carriers,
    /// A step of this experiment reaches its declared release (`window/release.rs`).
    Release(ExpId),
    /// A released step's job reaches its expiry (`window/expiry.rs`).
    Expire(super::window::expiry::Watch),
    /// The session's timer (`Session::next_timer`).
    Timer,
    /// An instrument opens with someone waiting (its own hours or the lab's): the dispatch that
    /// follows serves it (`ops/hours.rs`).
    Open(NodeId),
}

impl Kind {
    pub fn order(&self) -> Order {
        match self {
            Kind::Replan => Order::Replan,
            Kind::Up(_) => Order::Up,
            Kind::Breakdown(_) => Order::Breakdown,
            Kind::Unloaded(_) => Order::Unloaded,
            Kind::Crew(_) => Order::Crew,
            Kind::Arrive(_) => Order::Arrive,
            Kind::Join { .. } => Order::Join,
            Kind::Pickup { .. } => Order::Pickup,
            Kind::Shelved(_) => Order::Shelved,
            Kind::Deliver { .. } => Order::Deliver,
            Kind::Carriers => Order::Carriers,
            Kind::Release(_) => Order::Release,
            Kind::Expire(_) => Order::Expire,
            Kind::Timer => Order::Timer,
            Kind::Open(_) => Order::Open,
        }
    }
}

/// One internal event: when, its push order, and what.
#[derive(Debug, Clone)]
pub struct Event {
    pub time: f64,
    pub seq: u64,
    pub kind: Kind,
}

impl Event {
    /// Earliest first: time, then [`Order`], then push order.
    fn earlier(&self, other: &Self) -> Ordering {
        let by_time = self.time.total_cmp(&other.time);
        by_time.then(self.kind.order().cmp(&other.kind.order())).then(self.seq.cmp(&other.seq))
    }
}

impl PartialEq for Event {
    fn eq(&self, other: &Self) -> bool {
        self.earlier(other) == Ordering::Equal
    }
}

impl Eq for Event {}

impl PartialOrd for Event {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Reversed, so the max-heap pops the earliest event.
impl Ord for Event {
    fn cmp(&self, other: &Self) -> Ordering {
        other.earlier(self)
    }
}

/// The heap, its push counter, and the clock's floor (the last event popped or `advance`).
#[derive(Clone, Debug, Default)]
pub struct Events {
    heap: BinaryHeap<Event>,
    seq: u64,
    floor: f64,
}

impl Events {
    /// Schedule `kind` at `time`. Panics on a NaN time or one behind the last event popped.
    pub fn push(&mut self, time: f64, kind: Kind) {
        assert!(!time.is_nan(), "an event at NaN");
        assert!(time >= self.floor, "an event at {time} is behind the clock ({}): {kind:?}", self.floor);
        self.heap.push(Event { time: time + 0.0, seq: self.seq, kind });
        self.seq += 1;
    }

    /// The clock moved to `t` (a device completion moves it without popping anything here).
    /// Never lowers the floor.
    pub fn advance(&mut self, t: f64) {
        self.floor = self.floor.max(t);
    }

    /// When the next event is, if any.
    pub fn peek_time(&self) -> Option<f64> {
        self.heap.peek().map(|e| e.time)
    }

    /// The next event if it is at or before `t`.
    pub fn pop_due(&mut self, t: f64) -> Option<Event> {
        if self.peek_time()? > t {
            return None;
        }
        let event = self.heap.pop()?;
        self.floor = self.floor.max(event.time);
        Some(event)
    }

    pub fn len(&self) -> usize {
        self.heap.len()
    }

    pub fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    /// Keep only the events whose kind `keep` accepts (a snapshot's continuation drops the old
    /// session's timer, or the breakdowns with failures off). Order and push counter unchanged.
    pub fn retain(&mut self, mut keep: impl FnMut(&Kind) -> bool) {
        self.heap.retain(|e| keep(&e.kind));
    }

    /// Every pending event's kind, in no particular order.
    pub fn kinds(&self) -> impl Iterator<Item = &Kind> {
        self.heap.iter().map(|e| &e.kind)
    }
}
