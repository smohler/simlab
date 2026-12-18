//! FOLLOWING a timetable with RIGHT-SHIFT repair (Abumaizar and Svestka 1997): each entry goes
//! where the plan routed it, experiments are admitted in the plan's order, and each instrument
//! serves its sequence, idle until the entry it serves next is there (`Session::wait`). The rule
//! keeps a timetable (`Session::timetable`), so on a failure the work stays with its instrument
//! to wait for the repair, and every later entry shifts right in the same order.
//!
//! Two details keep it from deadlocking:
//! - **Storage is not held to its sequence.** A plate hotel serves the waiting plate that comes
//!   first in its plan and never waits for one: held to its order it deadlocks against
//!   admission, which needs its room.
//! - **Unplanned entries** (a park the plan did not need) are served when nothing planned is
//!   waiting, so they never block a sequence.
//!
//! An entry that will never come no longer holds its instrument: one given up on after
//! `MAX_ATTEMPTS` failures, and any of an experiment that has left.

use super::record::key_of;
use crate::engine::core::{Entry, ExpId, NodeId, MAX_ATTEMPTS};
use crate::graph::STORAGE_TRAITS;
use crate::scheduler::{compose, AdmitCtx, Init, PickCtx, RouteCtx, Served, Session};
use crate::planning::{Key, Timetable};
use rand::RngCore;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// One run following `plan`.
pub(super) struct Follow {
    plan: Arc<Timetable>,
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
}

impl Follow {
    pub fn new(plan: Arc<Timetable>, init: &Init) -> Self {
        let place: HashMap<Key, (NodeId, usize)> = plan.sequences.iter().flat_map(|(&n, seq)| seq.iter().enumerate().map(move |(i, p)| (p.key, (n, i)))).collect();
        let mut keys: HashMap<ExpId, Vec<Key>> = HashMap::new();
        place.keys().for_each(|k| keys.entry(k.exp).or_default().push(*k));
        let store: Vec<bool> = init.graph.nodes.iter().map(|n| n.traits == STORAGE_TRAITS).collect();
        let next = vec![0; store.len()];
        Self { plan, place, keys, store, next, behind: HashSet::new(), admitted: HashSet::new() }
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

    /// `key` is behind its instrument: started, or never to come.
    fn pass(&mut self, key: Key) {
        self.behind.insert(key);
        let Some(&(n, _)) = self.place.get(&key) else { return };
        let seq = self.plan.sequence(n);
        while self.next[n] < seq.len() && self.behind.contains(&seq[self.next[n]].key) {
            self.next[n] += 1;
        }
    }

    /// The entry given up on with this failure (`MAX_ATTEMPTS`) will never start.
    fn given_up(&mut self, entry: &Entry) {
        if entry.attempts.saturating_add(1) >= MAX_ATTEMPTS {
            self.pass(key_of(entry));
        }
    }

    /// A device refused `entry`, which had started: unless given up on, it is due again.
    fn refused(&mut self, entry: &Entry) {
        if entry.attempts.saturating_add(1) >= MAX_ATTEMPTS {
            return;
        }
        let key = key_of(entry);
        self.behind.remove(&key);
        if let Some(&(n, i)) = self.place.get(&key) {
            self.next[n] = self.next[n].min(i);
        }
    }
}

impl Session for Follow {
    fn timetable(&self) -> bool {
        true
    }

    /// Idle for the entry the plan serves next, unless this is storage, the sequence is done, or
    /// something the plan does not hold here may go first.
    fn wait(&self, ctx: &PickCtx) -> bool {
        let Some(due) = self.due(ctx.node).filter(|_| !self.store[ctx.node]) else { return false };
        ctx.waiting.iter().all(|e| key_of(e) != due && self.rank(e, ctx.node).is_some())
    }

    /// The entry the plan serves next; else, at storage, the waiting one planned first; else
    /// an unplanned one; else the one planned first.
    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        let due = self.due(ctx.node);
        if let Some(i) = ctx.waiting.iter().position(|e| Some(key_of(e)) == due) {
            return i;
        }
        let rank = |i: usize| self.rank(&ctx.waiting[i], ctx.node).unwrap_or(usize::MAX);
        let unplanned = ctx.waiting.iter().position(|e| self.rank(e, ctx.node).is_none());
        match unplanned.filter(|_| !self.store[ctx.node]) {
            Some(i) => i,
            None => (0..ctx.waiting.len()).min_by_key(|&i| (rank(i), i)).unwrap_or(0),
        }
    }

    /// Where the plan routed it; an entry it does not name goes where it could start soonest.
    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        let key = Key { exp: ctx.exp.id, step: ctx.step, visit: ctx.visit, plate: ctx.plate };
        match self.place.get(&key) {
            Some(&(n, _)) if ctx.candidates.iter().any(|c| c.node == n) => n,
            _ => compose::earliest_start(ctx),
        }
    }

    /// The next experiment in the plan's admission order, when it is waiting; else in submission order.
    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        let next = self.plan.admission.iter().find(|x| !self.admitted.contains(*x));
        next.and_then(|x| ctx.backlog.iter().position(|b| b == x)).unwrap_or_else(|| compose::fifo_submit(ctx))
    }

    fn on_admit(&mut self, exp: ExpId, _now: f64) {
        self.admitted.insert(exp);
    }

    fn on_start(&mut self, entry: &Entry, _at: NodeId, _now: f64) {
        self.pass(key_of(entry));
    }

    fn on_withdraw(&mut self, entry: &Entry, _at: NodeId, _now: f64) {
        self.given_up(entry);
    }

    fn on_complete(&mut self, served: &Served) {
        if !served.performed {
            self.refused(&served.entry);
        }
    }

    /// Whatever of `exp` the plan still names will never come.
    fn on_leave(&mut self, exp: ExpId, _now: f64) {
        let left = self.keys.get(&exp).cloned().unwrap_or_default();
        left.into_iter().for_each(|k| self.pass(k));
    }
}
