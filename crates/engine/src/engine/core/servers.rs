//! One [`Server`] per node (ENGINE_PLAN 1.1, 1.3): its state (`Idle`, `Busy` with the entry in
//! service and when it ends, or `Down` until a repair), its queue of [`Entry`]s, and running
//! stats kept on every change: the minutes queued, the jobs (waiting entries plus one if busy)
//! and the plates (the same, counting each plate of a Multi group). Work routed here and still
//! travelling is kept apart as INBOUND (no `EntryId` until it joins) and counted in every
//! candidate figure (`Server::candidate`), so a router sees what was already sent.
//!
//! The queue is in join order, which is [`EntryId`](super::entry::EntryId) order, and is
//! unordered as far as the rule is concerned: a rule's pick scans it (ENGINE_PLAN 6). `slots`
//! is the number of entries served at once, 1 for every class today (a Multi instrument serves
//! one experiment's batch at a time); it stays so a k-batch instrument needs no engine change.
//!
//! The fields are public so a rule can read them through `LabState`, which lends `&Servers`.
//! The engine changes them only through the methods, which keep the stats in step.

use super::entry::{Entry, NodeId};
use crate::scheduler::Candidate;

/// What a server is doing.
#[derive(Debug, Clone, PartialEq)]
pub enum ServerState {
    Idle,
    Busy { entry: Entry, until: f64 },
    Down { until: f64 },
}

#[derive(Debug, Clone)]
pub struct Server {
    pub state: ServerState,
    pub queue: Vec<Entry>,
    pub queued_minutes: f64,
    pub jobs: u32,
    pub plates: u32,
    pub slots: u8,
    /// Work routed here and still travelling (rebuild slice 5b): its minutes, jobs and plates.
    /// Not in the queue yet (it has no `EntryId` until it joins), but committed to this
    /// instrument, so every candidate figure a rule reads counts it.
    pub inbound_minutes: f64,
    pub inbound_jobs: u32,
    pub inbound_plates: u32,
    /// Entries served together with the one in `Busy`, in one run (a `batch` instrument, issue
    /// #26): each counted like the one in service.
    pub riders: Vec<Entry>,
    /// Finished plates still inside it, waiting for a carrier (`carry/held.rs`) or, for the
    /// `hotel_arm` minutes of its move, for its hotel's arm (`carry/hotel.rs`): it starts nothing
    /// while any is. Always 0 without `[[carrier]]`.
    pub held: u16,
    /// Finished plates in its hotel, waiting for a carrier (`carry/hotel.rs`): they block
    /// nothing, and each takes a slot. Always 0 without a `hotel`.
    pub shelved: u16,
}

impl Default for Server {
    fn default() -> Self {
        Self { state: ServerState::Idle, queue: Vec::new(), queued_minutes: 0.0, jobs: 0, plates: 0, slots: 1, inbound_minutes: 0.0, inbound_jobs: 0, inbound_plates: 0, riders: Vec::new(), held: 0, shelved: 0 }
    }
}

impl Server {
    /// `entry` joins the queue at its [`EntryId`](super::entry::EntryId) order: at the end for a
    /// fresh id, and back at its own place for a pinned entry a failure left where it was.
    pub fn join(&mut self, entry: Entry) {
        self.queued_minutes += entry.minutes;
        self.count(&entry, true);
        let at = self.queue.partition_point(|e| e.id < entry.id);
        self.queue.insert(at, entry);
    }

    /// A job of `minutes` and `plates` was sent here and is travelling.
    pub fn expect(&mut self, minutes: f64, plates: u16) {
        self.inbound_minutes += minutes;
        (self.inbound_jobs, self.inbound_plates) = (self.inbound_jobs + 1, self.inbound_plates + u32::from(plates));
    }

    /// A job sent here arrived (it joins the queue, or is routed on from a down instrument).
    pub fn arrived(&mut self, minutes: f64, plates: u16) {
        (self.inbound_jobs, self.inbound_plates) = (self.inbound_jobs - 1, self.inbound_plates - u32::from(plates));
        self.inbound_minutes = if self.inbound_jobs == 0 { 0.0 } else { self.inbound_minutes - minutes };
    }

    /// The minutes waiting for this instrument: queued, and on their way.
    pub fn pending_minutes(&self) -> f64 {
        self.queued_minutes + self.inbound_minutes
    }

    /// Take the waiting entry at `index` (a rule's pick) out of the queue.
    pub fn take(&mut self, index: usize) -> Entry {
        let entry = self.queue.remove(index);
        self.queued_minutes = if self.queue.is_empty() { 0.0 } else { self.queued_minutes - entry.minutes };
        self.count(&entry, false);
        entry
    }

    /// Every waiting entry, in join order, for a failure to route elsewhere.
    pub fn drain(&mut self) -> Vec<Entry> {
        (0..self.queue.len()).map(|_| self.take(0)).collect()
    }

    /// The waiting entries a failure moves elsewhere, in join order. A pinned one (a Retrieve,
    /// Park or Return at the plate's own storage node) stays and waits for the repair.
    pub fn drain_movable(&mut self) -> Vec<Entry> {
        self.drain_where(|_| true)
    }

    /// [`Server::drain_movable`], of those `take` says.
    pub fn drain_where(&mut self, take: impl Fn(&Entry) -> bool) -> Vec<Entry> {
        let moving: Vec<usize> = (0..self.queue.len()).filter(|&i| !self.queue[i].pinned() && take(&self.queue[i])).collect();
        // Taken from the back so each index still names its entry; then put back in join order.
        // (A `rev().map(take).rev()` chain runs `take` front to back, which shifts the indices:
        // the first failure with two movable waiters panicked here, rebuild slice 5b.)
        let mut taken: Vec<Entry> = moving.into_iter().rev().map(|i| self.take(i)).collect();
        taken.reverse();
        taken
    }

    pub fn is_idle(&self) -> bool {
        self.state == ServerState::Idle
    }

    /// Down for repair.
    pub fn is_down(&self) -> bool {
        matches!(self.state, ServerState::Down { .. })
    }

    /// Serve `entry` until `until`. Panics unless idle: one entry in service per server.
    pub fn start(&mut self, entry: Entry, until: f64) {
        assert_eq!(self.state, ServerState::Idle, "a start on a server that is not idle");
        self.count(&entry, true);
        self.state = ServerState::Busy { entry, until };
    }

    /// `entry` is served in the same run as the one in service.
    pub fn ride(&mut self, entry: Entry) {
        self.count(&entry, true);
        self.riders.push(entry);
    }

    /// The entries served with the one in service, now done (or refused) with it.
    pub fn take_riders(&mut self) -> Vec<Entry> {
        let riders = std::mem::take(&mut self.riders);
        riders.iter().for_each(|e| self.count(e, false));
        riders
    }

    /// The entry in service is done (or refused); the server is idle. `None` if it was not busy.
    pub fn finish(&mut self) -> Option<Entry> {
        let ServerState::Busy { entry, .. } = std::mem::replace(&mut self.state, ServerState::Idle) else {
            return None;
        };
        self.count(&entry, false);
        Some(entry)
    }

    /// Out of service until `until`; whatever was in service comes back.
    pub fn down(&mut self, until: f64) -> Option<Entry> {
        let served = self.finish();
        self.state = ServerState::Down { until };
        served
    }

    /// Repaired.
    pub fn up(&mut self) {
        if matches!(self.state, ServerState::Down { .. }) {
            self.state = ServerState::Idle;
        }
    }

    /// Minutes until the server can start something new: the rest of the service in progress,
    /// or of the repair.
    pub fn residual(&self, now: f64) -> f64 {
        match self.state {
            ServerState::Idle => 0.0,
            ServerState::Busy { until, .. } | ServerState::Down { until } => (until - now).max(0.0),
        }
    }

    /// Idle with someone waiting: the dispatch step serves it.
    pub fn dispatchable(&self) -> bool {
        self.state == ServerState::Idle && self.held == 0 && !self.queue.is_empty()
    }

    /// This server as a routing candidate for a step of `minutes`, reached after `transit`:
    /// it could start at the later of arrival and the end of everything ahead of it.
    pub fn candidate(&self, at: (NodeId, usize), transit: f64, minutes: f64, now: f64) -> Candidate {
        let (node, bench) = at;
        let residual = self.residual(now);
        let queued_minutes = self.pending_minutes();
        let start_est = (now + transit).max(now + residual + queued_minutes);
        let (jobs, plates) = (self.jobs + self.inbound_jobs, self.plates + self.inbound_plates);
        Candidate { node, bench, transit, minutes, residual, queued_minutes, jobs, plates, start_est, finish_est: start_est + minutes }
    }

    fn count(&mut self, entry: &Entry, add: bool) {
        let plates = u32::from(entry.plates);
        if add {
            (self.jobs, self.plates) = (self.jobs + 1, self.plates + plates);
        } else {
            (self.jobs, self.plates) = (self.jobs - 1, self.plates - plates);
        }
    }
}

/// Every node's server, by node id, and the nodes TOUCHED since the last dispatch (an entry
/// joined, a service ended, a repair): the only ones that can have become dispatchable, since a
/// dispatch leaves none dispatchable (rebuild slice 5b; scanning every server each pass was a
/// hotspot at 216 instruments).
#[derive(Debug, Clone)]
pub struct Servers {
    pub list: Vec<Server>,
    touched: Vec<NodeId>,
}

impl Servers {
    pub fn new(nodes: usize) -> Self {
        Self { list: vec![Server::default(); nodes], touched: Vec::new() }
    }

    /// `node` changed in a way that can make it dispatchable.
    pub fn touch(&mut self, node: NodeId) {
        self.touched.push(node);
    }

    /// The servers the dispatch step serves this instant, in node-id order (ENGINE_PLAN 1.2):
    /// of those touched since the last call, the ones idle with someone waiting.
    pub fn dispatchable(&mut self) -> Vec<NodeId> {
        let mut nodes = std::mem::take(&mut self.touched);
        nodes.sort_unstable();
        nodes.dedup();
        nodes.retain(|&n| self.list[n].dispatchable());
        nodes
    }
}
