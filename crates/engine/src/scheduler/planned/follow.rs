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
//!
//! **Re-planning** (`Follow::replanning`, `replan.rs`): at each failure the plan is REVISED
//! instead (`Session::replans`): the rest of the day is planned again from the run as it stands,
//! or the failed instrument's work is inserted again (insertion repair), and followed from there,
//! with what is behind and who was admitted kept (`Book::revise`).

use super::record::key_of;
use crate::engine::core::{Entry, ExpId, NodeId, Snapshot, MAX_ATTEMPTS};
use crate::engine::DayPlan;
use crate::graph::STORAGE_TRAITS;
use crate::planning::{Key, Timetable};
use super::replan::Replanner;
use crate::scheduler::{compose, AdmitCtx, Init, PickCtx, RouteCtx, Served, Session};
use rand::RngCore;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// One run following a plan: the session the engine talks to; the plan's book does the work.
#[derive(Clone)]
pub(super) struct Follow {
    book: Book,
    /// What re-plans the rest of the day at a failure (`replan.rs`), if the plan is revised.
    replan: Option<Replanner>,
    /// The first plan's figures, and the re-plans so far (`Session::day_plan`).
    day: DayPlan,
}

impl Follow {
    pub fn new(plan: Arc<Timetable>, init: &Init) -> Self {
        Self { day: super::figures::day_plan(init, &plan), book: Book::new(plan, init), replan: None }
    }

    /// Follow `plan`, revising it with `replanner` at each failure.
    pub fn replanning(plan: Arc<Timetable>, init: &Init, replanner: Replanner) -> Self {
        let mut follow = Self::new(plan, init);
        follow.day.repair = replanner.repair().name().into();
        Self { replan: Some(replanner), ..follow }
    }
}

/// The plan, and how far each instrument is through its sequence.
#[derive(Clone)]
struct Book {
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

impl Book {
    fn new(plan: Arc<Timetable>, init: &Init) -> Self {
        let (place, keys) = index(&plan);
        let store: Vec<bool> = init.graph.nodes.iter().map(|n| n.traits == STORAGE_TRAITS).collect();
        let next = vec![0; store.len()];
        Self { plan, place, keys, store, next, behind: HashSet::new(), admitted: HashSet::new() }
    }

    /// Follow `plan` from here on: what is behind and who was admitted stay so, and each
    /// instrument starts its new sequence at the first entry not behind it.
    fn revise(&mut self, plan: Arc<Timetable>) {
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

    /// Idle for the entry the plan serves next, unless this is storage, the sequence is done, or
    /// something the plan does not hold here may go first.
    fn waits(&self, ctx: &PickCtx) -> bool {
        let this = self;
        let Some(due) = this.due(ctx.node).filter(|_| !this.store[ctx.node]) else { return false };
        ctx.waiting.iter().all(|e| key_of(e) != due && this.rank(e, ctx.node).is_some())
    }

    /// The entry the plan serves next; else, at storage, the waiting one planned first; else
    /// an unplanned one; else the one planned first.
    fn choose(&self, ctx: &PickCtx) -> usize {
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
    fn routed(&self, ctx: &RouteCtx) -> NodeId {
        let key = Key { exp: ctx.exp.id, step: ctx.step, visit: ctx.visit, plate: ctx.plate };
        match self.place.get(&key) {
            Some(&(n, _)) if ctx.candidates.iter().any(|c| c.node == n) => n,
            _ => compose::earliest_start(ctx),
        }
    }

    /// The next experiment in the plan's admission order, when it is waiting; else in submission order.
    fn admits(&self, ctx: &AdmitCtx) -> usize {
        let next = self.plan.admission.iter().find(|x| !self.admitted.contains(*x));
        next.and_then(|x| ctx.backlog.iter().position(|b| b == x)).unwrap_or_else(|| compose::fifo_submit(ctx))
    }

    fn admit(&mut self, exp: ExpId) {
        self.admitted.insert(exp);
    }

    /// `key` is behind its instrument: started, or never to come.
    fn pass(&mut self, key: Key) {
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
    fn failed(&mut self, entry: &Entry, started: bool) {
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
    fn leave(&mut self, exp: ExpId) {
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

impl Session for Follow {
    fn timetable(&self) -> bool {
        true
    }

    fn replans(&self) -> bool {
        self.replan.is_some()
    }

    fn on_replan(&mut self, now: Option<&Snapshot>) {
        if let Some(replanner) = &self.replan {
            let now = now.expect("a rule that re-plans needs a run it can copy: the in-process transport, not a fleet");
            let plan = replanner.revise(now, &self.book.plan);
            self.book.revise(Arc::new(plan));
            self.day.replans += 1;
        }
    }

    fn day_plan(&self) -> Option<DayPlan> {
        Some(self.day.clone())
    }

    fn wait(&self, ctx: &PickCtx) -> bool {
        self.book.waits(ctx)
    }

    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        self.book.choose(ctx)
    }

    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        self.book.routed(ctx)
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        self.book.admits(ctx)
    }

    fn on_admit(&mut self, exp: ExpId, _now: f64) {
        self.book.admit(exp);
    }

    fn on_start(&mut self, entry: &Entry, _at: NodeId, _now: f64) {
        self.book.pass(key_of(entry));
    }

    fn on_withdraw(&mut self, entry: &Entry, _at: NodeId, _now: f64) {
        self.book.failed(entry, false);
    }

    fn on_complete(&mut self, served: &Served) {
        if !served.performed {
            self.book.failed(&served.entry, true);
        }
    }

    fn on_leave(&mut self, exp: ExpId, _now: f64) {
        self.book.leave(exp);
    }
}
