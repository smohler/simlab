//! The starts at one instrument with and without a routed entry, and the lasting-delay cost of
//! putting it there: the arithmetic of ldr, apart from what it reads off the lab.

use crate::parameters::Hours;

/// One entry of a queue as ldr serves it in its head: its key, its minutes there, when it can be
/// there, and the hours in which it may start there.
#[derive(Debug, Clone, Copy)]
pub struct Item {
    pub key: f64,
    pub minutes: f64,
    pub avail: f64,
    pub hours: Hours,
}

/// When each of `items` (in the order served: by key, ties in join order) starts on an instrument
/// free from `free`, one at a time, each the first in that order that is there and may start;
/// nothing further arrives. Infinite for one that never can.
pub fn starts(free: f64, items: &[Item]) -> Vec<f64> {
    let mut start = vec![f64::INFINITY; items.len()];
    let (mut t, mut first) = (free, 0);
    while let Some((i, at)) = next(items, &start, first, t) {
        (start[i], t) = (at, at + items[i].minutes);
        while first < items.len() && start[first].is_finite() {
            first += 1;
        }
    }
    start
}

/// The item not yet started that can start soonest at or after `t` (when it is there, in its
/// hours), the first in order among equals: at once the first not yet started when it can
/// start at `t`, as it mostly can.
fn next(items: &[Item], start: &[f64], first: usize, t: f64) -> Option<(usize, f64)> {
    let ready = |i: usize| (i, items[i].hours.next_open(items[i].avail.max(t)));
    if let Some(head) = (first < items.len()).then(|| ready(first)).filter(|h| h.1 == t) {
        return Some(head);
    }
    let open = (first..items.len()).filter(|&i| start[i].is_infinite()).map(ready).filter(|p| p.1.is_finite());
    open.min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
}

/// A queue's starts without and with a routed entry, which is served after every entry of key at
/// most its own.
#[derive(Debug, Clone)]
pub struct Insertion {
    pub before: Vec<f64>,
    pub after: Vec<f64>,
    pub at: usize,
}

impl Insertion {
    pub fn new(free: f64, queue: &[Item], entry: Item) -> Self {
        let at = queue.partition_point(|q| q.key <= entry.key);
        let mut with = queue.to_vec();
        with.insert(at, entry);
        Self { before: starts(free, queue), after: starts(free, &with), at }
    }

    /// When the routed entry starts.
    pub fn start(&self) -> f64 {
        self.after[self.at]
    }

    /// When queued entry `i` starts with the routed one there.
    pub fn delayed(&self, i: usize) -> f64 {
        self.after[if i < self.at { i } else { i + 1 }]
    }

    /// The lasting-delay cost of a routed entry of `minutes`: the later of its own finish and
    /// `bound`, plus each queued entry's delay times `share(i, delay)`, the part of it that is
    /// expected to reach and stay.
    pub fn cost(&self, minutes: f64, bound: f64, share: impl Fn(usize, f64) -> f64) -> f64 {
        let delays = (0..self.before.len()).map(|i| (i, self.delayed(i) - self.before[i]));
        let lasting: f64 = delays.filter(|&(_, d)| d > 1e-9 && d.is_finite()).map(|(i, d)| d * share(i, d)).sum();
        (self.start() + minutes).max(bound) + lasting
    }
}
