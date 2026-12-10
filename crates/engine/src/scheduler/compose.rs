//! The shared building blocks of the rebuilt rules (rebuild slice 5a, ENGINE_PLAN 2.3).
//!
//! **Routers** answer `Session::route` from the candidates the engine lists, in node-id order;
//! every tie goes to the lowest node id.
//! - [`uniform`]: any up candidate, equally likely, from the rule's own stream.
//! - [`earliest_start`]: least `start_est` (transit plus the work ahead there). The NEUTRAL
//!   routing a rule that defines only a discipline states.
//! - [`eft`]: least `finish_est`, the start plus THIS instrument's own minutes.
//! - [`least_work`]: least work left THERE once the step joins (`residual + queued_minutes` plus
//!   this instrument's own minutes for it), ignoring transit.
//! - [`fewest_jobs`]: fewest plates there (a Multi group counts its plates), ties to least work
//!   as [`least_work`] reads it.
//!
//! **Picks** answer `Session::pick` (an index into the queue) and `Session::admit` (an index into
//! the backlog). FIFO is every rule's tie-break (Q2): at an instrument, earliest `ready`, then
//! lowest [`EntryId`](crate::engine::core::EntryId); in the backlog, earliest submission, then
//! lowest experiment id. [`keyed_min`]/[`keyed_max`] and [`admit_min`]/[`admit_max`] order by a
//! key and break its ties FIFO: never "the last maximum" (the accidental LCFS that bare
//! `max_by_key` produced, `tests/it/sched/deepqueue/`).

use super::context::{AdmitCtx, Candidate, PickCtx, RouteCtx};
use crate::engine::core::{Entry, ExpView, NodeId};
use rand::{Rng, RngCore};
use std::cmp::Ordering;

pub fn uniform(ctx: &RouteCtx, rng: &mut dyn RngCore) -> NodeId {
    assert!(!ctx.candidates.is_empty(), "routing with no candidate");
    ctx.candidates[rng.gen_range(0..ctx.candidates.len())].node
}

/// [`earliest_start`] with the router signature, for a rule built from parts (`keyed`).
pub fn neutral(ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
    earliest_start(ctx)
}

pub fn earliest_start(ctx: &RouteCtx) -> NodeId {
    argmin(ctx.candidates, |c| c.start_est)
}

pub fn eft(ctx: &RouteCtx) -> NodeId {
    argmin(ctx.candidates, |c| c.finish_est)
}

pub fn least_work(ctx: &RouteCtx) -> NodeId {
    argmin(ctx.candidates, work_there)
}

pub fn fewest_jobs(ctx: &RouteCtx) -> NodeId {
    best(ctx.candidates, |a, b| a.plates.cmp(&b.plates).then(work_there(a).total_cmp(&work_there(b))).then(a.node.cmp(&b.node))).node
}

fn work_there(c: &Candidate) -> f64 {
    c.residual + c.queued_minutes + c.minutes
}

/// The candidate of least `key`; ties to the lowest node id.
pub fn argmin(candidates: &[Candidate], key: impl Fn(&Candidate) -> f64) -> NodeId {
    best(candidates, |a, b| key(a).total_cmp(&key(b)).then(a.node.cmp(&b.node))).node
}

/// The waiting entry that joined first.
pub fn fifo(ctx: &PickCtx) -> usize {
    index(ctx.waiting, fifo_order)
}

/// The backlog's earliest submission (ties to the lowest id). The gate keeps its backlog in
/// arrival order, which IS `(submit, id)` order (arrivals are applied sorted by both and removed
/// in place), so that is its head: scanning thousands of waiting experiments per admission was a
/// hotspot (rebuild slice 5b). Debug builds check the order on every call.
pub fn fifo_submit(ctx: &AdmitCtx) -> usize {
    let view = |i: usize| ctx.exps.get(ctx.backlog[i]);
    debug_assert!((1..ctx.backlog.len()).all(|i| submit_order(view(i - 1), view(i)).is_lt()), "a backlog out of submission order");
    assert!(!ctx.backlog.is_empty(), "a choice among nothing");
    0
}

/// The waiting entry with the least `key(entry, its experiment, now)`; ties FIFO.
pub fn keyed_min(ctx: &PickCtx, key: impl Fn(&Entry, &ExpView, f64) -> f64) -> usize {
    let k = |e: &Entry| key(e, ctx.exps.get(e.exp), ctx.now);
    index(ctx.waiting, |a, b| k(a).total_cmp(&k(b)).then(fifo_order(a, b)))
}

/// The waiting entry with the least key; ties to an entry of the experiment the instrument served
/// last (`PickCtx::incumbent`), then FIFO. Used by the rules whose key changes as work is done
/// (llf, srtf), where a tie is otherwise a coin flip between two jobs that swap on every pick.
pub fn keyed_min_sticky(ctx: &PickCtx, key: impl Fn(&Entry, &ExpView, f64) -> f64) -> usize {
    let k = |e: &Entry| key(e, ctx.exps.get(e.exp), ctx.now);
    let held = |e: &Entry| ctx.incumbent == Some(e.exp);
    index(ctx.waiting, |a, b| k(a).total_cmp(&k(b)).then(held(b).cmp(&held(a))).then(fifo_order(a, b)))
}

/// The waiting entry with the greatest key; ties FIFO.
pub fn keyed_max(ctx: &PickCtx, key: impl Fn(&Entry, &ExpView, f64) -> f64) -> usize {
    let k = |e: &Entry| key(e, ctx.exps.get(e.exp), ctx.now);
    index(ctx.waiting, |a, b| k(b).total_cmp(&k(a)).then(fifo_order(a, b)))
}

/// The backlog experiment with the least `key(experiment, now)`; ties FIFO by submission.
pub fn admit_min(ctx: &AdmitCtx, key: impl Fn(&ExpView, f64) -> f64) -> usize {
    let view = |i: usize| ctx.exps.get(ctx.backlog[i]);
    let k = |i: usize| key(view(i), ctx.now);
    index_by(ctx.backlog.len(), |a, b| k(a).total_cmp(&k(b)).then(submit_order(view(a), view(b))))
}

/// The backlog experiment with the greatest key; ties FIFO by submission.
pub fn admit_max(ctx: &AdmitCtx, key: impl Fn(&ExpView, f64) -> f64) -> usize {
    let view = |i: usize| ctx.exps.get(ctx.backlog[i]);
    let k = |i: usize| key(view(i), ctx.now);
    index_by(ctx.backlog.len(), |a, b| k(b).total_cmp(&k(a)).then(submit_order(view(a), view(b))))
}

fn fifo_order(a: &Entry, b: &Entry) -> Ordering {
    a.ready.total_cmp(&b.ready).then(a.id.cmp(&b.id))
}

fn submit_order(a: &ExpView, b: &ExpView) -> Ordering {
    a.submit.total_cmp(&b.submit).then(a.id.cmp(&b.id))
}

fn best<T>(items: &[T], order: impl Fn(&T, &T) -> Ordering) -> &T {
    &items[index(items, order)]
}

/// The index of the least item under `order`. Panics on an empty slice: the engine only asks
/// when there is something to choose.
fn index<T>(items: &[T], order: impl Fn(&T, &T) -> Ordering) -> usize {
    index_by(items.len(), |a, b| order(&items[a], &items[b]))
}

fn index_by(n: usize, order: impl Fn(usize, usize) -> Ordering) -> usize {
    assert!(n > 0, "a choice among nothing");
    (1..n).fold(0, |best, i| if order(i, best) == Ordering::Less { i } else { best })
}
