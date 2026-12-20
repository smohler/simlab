//! The BOOK a followed plan keeps (`follow.rs`): where each entry is routed and its place in its
//! instrument's sequence, how far each instrument is through it, who was admitted, and from
//! these what an instrument serves next, whether it waits for it, where a step goes and who is
//! admitted. Moved out of `follow.rs` when the non-delay form took it past the 250-line limit;
//! the move was behaviour-preserving (only visibility changed).

use super::record::key_of;
use crate::engine::core::{Entry, ExpId, NodeId, MAX_ATTEMPTS};
use crate::graph::STORAGE_TRAITS;
use crate::planning::{Key, Timetable};
use crate::scheduler::{compose, AdmitCtx, Init, PickCtx, RouteCtx};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// The plan, and how far each instrument is through its sequence.
#[derive(Clone)]
pub(super) struct Book {
    pub(super) plan: Arc<Timetable>,
    /// Where each entry is routed, and its place in that instrument's sequence.
    place: HashMap<Key, (NodeId, usize)>,
    /// Each experiment's entries.
    keys: HashMap<ExpId, Vec<Key>>,
    /// Which nodes are storage, never held to their sequence.
    store: Vec<bool>,
    /// Per instrument, the first place in its sequence not known to be behind it.
    next: Vec<usize>,
    /// Entries started or never to come, and experiments admitted.
    behind: HashSet<Key>,
    admitted: HashSet<ExpId>,
    /// Never idle while a plate waits (`Follow::nondelay`).
    pub(super) nondelay: bool,
}

impl Book {
    pub(super) fn new(plan: Arc<Timetable>, init: &Init) -> Self {
        let (place, keys) = index(&plan);
        let store: Vec<bool> = init.graph.nodes.iter().map(|n| n.traits == STORAGE_TRAITS).collect();
        let next = vec![0; store.len()];
        Self { plan, place, keys, store, next, behind: HashSet::new(), admitted: HashSet::new(), nondelay: false }
    }

    /// Follow `plan` from here on: what is behind and who was admitted stay so, and each
    /// instrument starts its new sequence at the first entry not behind it.
    pub(super) fn revise(&mut self, plan: Arc<Timetable>) {
        (self.place, self.keys) = index(&plan);
        self.plan = plan;
        self.next.iter_mut().for_each(|n| *n = 0);
        (0..self.next.len()).for_each(|n| self.skip(n));
    }

    /// The entry `node`'s plan serves next: the first of its sequence not behind it.
    fn due(&self, node: NodeId) -> Option<Key> {
        let seq = self.plan.sequence(node);
        seq.get(self.next[node]..)?.iter().map(|p| p.key).find(|k| !self.behind.contains(k))
    }

    /// `entry`'s place in `node`'s sequence, if the plan has it there.
    fn rank(&self, entry: &Entry, node: NodeId) -> Option<usize> {
        self.place.get(&key_of(entry)).filter(|(n, _)| *n == node).map(|&(_, i)| i)
    }

    /// Idle for the entry the plan serves next, unless this is storage, the plan is followed
    /// non-delay, the sequence is done, or something the plan does not hold here may go first.
    pub(super) fn waits(&self, ctx: &PickCtx) -> bool {
        let this = self;
        let Some(due) = this.due(ctx.node).filter(|_| !this.store[ctx.node] && !this.nondelay) else { return false };
        ctx.waiting.iter().all(|e| key_of(e) != due && this.rank(e, ctx.node).is_some())
    }

    /// The entry the plan serves next; else, at storage, the waiting one planned first; else
    /// an unplanned one; else the one planned first.
    pub(super) fn choose(&self, ctx: &PickCtx) -> usize {
        let this = self;
        let due = this.due(ctx.node);
        if let Some(i) = ctx.waiting.iter().position(|e| Some(key_of(e)) == due) {
            return i;
        }
        let rank = |i: usize| this.rank(&ctx.waiting[i], ctx.node).unwrap_or(usize::MAX);
        let unplanned = ctx.waiting.iter().position(|e| this.rank(e, ctx.node).is_none());
        match unplanned.filter(|_| !this.store[ctx.node]) {
            Some(i) => i,
            None => (0..ctx.waiting.len()).min_by_key(|&i| (rank(i), i)).unwrap_or(0),
        }
    }

    /// Where the plan routed it; an entry it does not name goes where it could start soonest.
    pub(super) fn routed(&self, ctx: &RouteCtx) -> NodeId {
        let key = Key { exp: ctx.exp.id, step: ctx.step, visit: ctx.visit, plate: ctx.plate };
        match self.place.get(&key) {
            Some(&(n, _)) if ctx.candidates.iter().any(|c| c.node == n) => n,
            _ => compose::earliest_start(ctx),
        }
    }

    /// The next experiment in the plan's admission order, when it is waiting; else in submission order.
    pub(super) fn admits(&self, ctx: &AdmitCtx) -> usize {
        let next = self.plan.admission.iter().find(|x| !self.admitted.contains(*x));
        next.and_then(|x| ctx.backlog.iter().position(|b| b == x)).unwrap_or_else(|| compose::fifo_submit(ctx))
    }

    pub(super) fn admit(&mut self, exp: ExpId) {
        self.admitted.insert(exp);
    }

    /// `key` is behind its instrument: started, or never to come.
    pub(super) fn pass(&mut self, key: Key) {
        self.behind.insert(key);
        let Some(&(n, _)) = self.place.get(&key) else { return };
        self.skip(n);
    }

    /// `n`'s place moves past every entry behind it.
    fn skip(&mut self, n: NodeId) {
        let seq = self.plan.sequence(n);
        while self.next[n] < seq.len() && self.behind.contains(&seq[self.next[n]].key) {
            self.next[n] += 1;
        }
    }

    /// `entry` met a failure, before its start or (a device's refusal) after it. Given up on
    /// (`MAX_ATTEMPTS`), it will never start; refused after its start, it is due again.
    pub(super) fn failed(&mut self, entry: &Entry, started: bool) {
        let key = key_of(entry);
        if entry.attempts.saturating_add(1) >= MAX_ATTEMPTS {
            return self.pass(key);
        }
        if started && self.behind.remove(&key)
            && let Some(&(n, i)) = self.place.get(&key)
        {
            self.next[n] = self.next[n].min(i);
        }
    }

    /// Whatever of `exp` the plan still names will never come.
    pub(super) fn leave(&mut self, exp: ExpId) {
        let left = self.keys.get(&exp).cloned().unwrap_or_default();
        left.into_iter().for_each(|k| self.pass(k));
    }
}

/// Where each entry is routed, and its place in that instrument's sequence.
type Places = HashMap<Key, (NodeId, usize)>;

/// Where each entry of `plan` is routed and its place in that sequence, and each experiment's entries.
fn index(plan: &Timetable) -> (Places, HashMap<ExpId, Vec<Key>>) {
    let place: HashMap<Key, (NodeId, usize)> = plan.sequences.iter().flat_map(|(&n, seq)| seq.iter().enumerate().map(move |(i, p)| (p.key, (n, i)))).collect();
    let mut keys: HashMap<ExpId, Vec<Key>> = HashMap::new();
    place.keys().for_each(|k| keys.entry(k.exp).or_default().push(*k));
    (place, keys)
}
