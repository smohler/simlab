//! Per-node reservation calendar.
//!
//! `busy` used to be a bare `Vec<f64>` holding one scalar per node: the timestamp
//! that node is next free. A scalar cannot represent a GAP, and that is the whole
//! defect. `visit` did `busy[node] = max(arrive, busy[node]) + dur`, which is
//! monotone non-decreasing, so every reservation ever made at a node pushed its
//! single watermark further out. Experiments are dispatched in scheduler order and
//! each is walked start-to-finish before the next begins, so a dot whose own
//! timeline sits EARLIER than an already-booked interval was made to wait behind
//! it — even when the node stood idle for the entire window the dot needed.
//!
//! Measured on `tests/busyratchet.rs`'s fixture: a dot waited 1966 minutes for a
//! node whose reservations totalled 1005 minutes. A wait cannot exceed the work
//! the node actually did; the surplus was pure watermark.
//!
//! So a node keeps its reservations, sorted and disjoint, and a visit takes the
//! FIRST interval of the length it needs at or after its arrival. `free_at` (the
//! end of the last reservation) is read by name (`free_at`, `watermarks`); the
//! calendar has no `Deref` and no `DerefMut` (removed in rebuild slice 12: the
//! rules no longer rank on `busy[node]`, they route on the live minutes the event
//! core hands them), so nothing can move the watermark while booking nothing.
//! `set_free_at` says "this node is occupied until t", `book` a real interval.

/// Reservations per node: sorted by start, disjoint (`book` merges on overlap),
/// alongside the next-free watermark.
#[derive(Clone, Debug)]
pub struct Busy {
    free_at: Vec<f64>,
    booked: Vec<Vec<(f64, f64)>>,
}

impl Busy {
    /// When `node` is next free: the end of its last reservation.
    pub fn free_at(&self, node: usize) -> f64 {
        self.free_at[node]
    }

    /// Every node's `free_at`, in node order.
    pub fn watermarks(&self) -> &[f64] {
        &self.free_at
    }

    pub fn new(nodes: usize) -> Self {
        Self { free_at: vec![0.0; nodes], booked: vec![Vec::new(); nodes] }
    }

    /// Earliest start at or after `earliest` where `node` is free for `dur`.
    ///
    /// First fit, not best fit: the reservations are disjoint and sorted, so one
    /// forward scan suffices — skip anything already over, stop as soon as the
    /// hole ahead of the next reservation is wide enough, otherwise jump past it.
    ///
    /// "Skip anything already over" is a binary search (rebuild slice 0): sorted
    /// by start and disjoint (`book` merges on touch) means the ends are sorted
    /// too, so the reservations over by `earliest` are a prefix. It used to be a
    /// scan from index 0 on every call, O(bookings) per visit; the result is
    /// identical, which `first_fit_skips_the_prefix_the_old_scan_skipped` pins
    /// against the old loop.
    pub fn first_fit(&self, node: usize, earliest: f64, dur: f64) -> f64 {
        let slots = &self.booked[node];
        let over = slots.partition_point(|&(_, end)| end <= earliest);
        let mut t = earliest;
        for &(start, end) in &slots[over..] {
            if end <= t {
                continue;
            }
            if start >= t + dur {
                break;
            }
            t = end;
        }
        t
    }

    /// Reserve `[start, end)` on `node`, merging into any reservation it touches
    /// so the disjoint-and-sorted invariant `first_fit` relies on always holds.
    /// Callers that overlap on purpose (failure downtime lands at the instant it
    /// happens, whatever else is booked) are therefore safe.
    pub fn book(&mut self, node: usize, start: f64, end: f64) {
        let slots = &mut self.booked[node];
        let at = slots.partition_point(|&(s, _)| s < start);
        slots.insert(at, (start, end));
        merge_from(slots, at.saturating_sub(1));
        self.free_at[node] = slots.last().map_or(0.0, |&(_, e)| e);
    }

    /// Declare `node` occupied until `t` and nothing else — the watermark-only
    /// write that `DerefMut` used to allow, made explicit and made honest: the
    /// node's calendar becomes the single reservation `[0, t)`, so `free_at` and
    /// `booked` agree by construction and `first_fit` cannot hand out a slot the
    /// watermark says is taken. Replaces rather than merges, so a fixture may
    /// lower a node's watermark between two reads of the calendar.
    pub fn set_free_at(&mut self, node: usize, t: f64) {
        self.booked[node].clear();
        if t > 0.0 {
            self.booked[node].push((0.0, t));
        }
        self.free_at[node] = t.max(0.0);
    }

    /// Occupy `node` for `dur`, waiting only for a real conflict.
    /// Returns `(arrival, departure, idle)`.
    pub fn reserve(&mut self, node: usize, transit: f64, dur: f64, t: f64) -> (f64, f64, f64) {
        let arrive = t + transit;
        let start = self.first_fit(node, arrive, dur);
        self.book(node, start, start + dur);
        (arrive, start + dur, (start - arrive).max(0.0))
    }

    /// As `reserve` but WITHOUT booking: the caller waits out a conflict yet does
    /// not hold the node (`Devices::peek`'s contract).
    pub fn peek(&self, node: usize, transit: f64, dur: f64, t: f64) -> (f64, f64, f64) {
        let arrive = t + transit;
        let start = self.first_fit(node, arrive, dur);
        (arrive, start + dur, (start - arrive).max(0.0))
    }

    /// Minutes of reservation held on `node` — the work it actually did, as
    /// opposed to `free_at[node]`, which is only when it was last touched.
    pub fn booked_minutes(&self, node: usize) -> f64 {
        self.booked[node].iter().map(|&(s, e)| e - s).sum()
    }
}

/// Merge `slots[from..]` forward while consecutive entries touch or overlap.
fn merge_from(slots: &mut Vec<(f64, f64)>, from: usize) {
    let mut i = from;
    while i + 1 < slots.len() {
        if slots[i + 1].0 > slots[i].1 {
            i += 1;
            continue;
        }
        slots[i].1 = slots[i].1.max(slots[i + 1].1);
        slots.remove(i + 1);
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod firstfit;
