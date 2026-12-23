//! ucf (unblock, then cheapest first): a carrier order (`Session::carry`) for labs with little room
//! at their instruments. Instrument order, admission and routing are srtf's (least remaining
//! work; earliest-start routing).
//!
//! When free units can take two or more waiting moves, at time `t`, each move `m` (plates of
//! experiment `j` from `o` to `d`, loaded leg `tau`) is ranked on, in turn, lower first, ties to
//! the oldest move:
//!
//! 1. `0` if it empties an instrument at whose door a unit holds plates (`o` is not storage, has a
//!    finished plate inside, or in its hotel, and a unit holds at its door): it frees two
//!    resources at once, the instrument (or a slot of its hotel) and the holding unit; else `1`.
//! 2. Its cost in carrier minutes, `v + tau + max(0, A - t - v - tau)`: `v` the empty leg of the
//!    nearest free unit on shift whose kind serves `o` and `d` (the unit the engine sends), and
//!    `A` when `d` could take the plates in: `t` if `d` is storage or its stack has a place for
//!    them (a place not taken by plates waiting there; plates a unit holds at its door wait at the
//!    door, not in the stack; a hotel is a stack of the slots its finished plates do not take);
//!    otherwise `t` + the rest of `d`'s service + [`PICKUP_MINUTES`] if a
//!    finished plate is inside `d` + the minutes of the entries queued at `d` whose experiments
//!    have no more work left than `j` (they go first under srtf) + the minutes of the moves on a
//!    unit's way to `d` that were asked for before `m` (ties: the lower experiment, then step).
//!    The last term keeps two moves from being sent back to back to one instrument; it counts
//!    only EARLIER moves, so that two plates bound for one instrument do not each count the
//!    other as ahead of itself and both wait.
//! 3. Its experiment's remaining work (`ExpView::work_remaining`).
//!
//! The cost counts the time the unit would HOLD the plates at a full door, so a move that would
//! arrive early waits while one that can be delivered now goes. [`PICKUP_MINUTES`] is a tuned
//! estimate of how long a blocked instrument waits for its pickup, not derived. The estimates are
//! planned figures: a service that runs long or short is not foreseen.
//!
//! On a lab without carriers no move ever waits for a unit, the engine never asks for a carrier
//! order, and ucf runs exactly as srtf.

use crate::engine::core::{ExpId, LabState, NodeId};
use crate::scheduler::{srtf, AdmitCtx, CarryCtx, Init, MoveView, PickCtx, Scheduler, Session};
use rand::RngCore;
use std::cmp::Ordering;

use super::units::{is_storage, nearest_free};

/// Minutes a blocked destination is expected to wait for a unit to take its finished plate out.
pub const PICKUP_MINUTES: f64 = 5.0;

/// The rule: srtf's order, admission and routing, and the ucf carrier order.
#[derive(Debug, Clone, Copy)]
pub struct Ucf;

impl Scheduler for Ucf {
    fn name(&self) -> &'static str {
        "ucf"
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(Ucf)
    }
}

impl Session for Ucf {
    fn pick(&self, ctx: &PickCtx, rng: &mut dyn RngCore) -> usize {
        srtf().pick(ctx, rng)
    }

    fn admit(&self, ctx: &AdmitCtx, rng: &mut dyn RngCore) -> usize {
        srtf().admit(ctx, rng)
    }

    fn carry(&self, ctx: &CarryCtx) -> usize {
        order(ctx)
    }
}

/// The ucf choice among `ctx.moves`: least (unblocks, cost, remaining work), then the oldest.
pub fn order(ctx: &CarryCtx) -> usize {
    let key = |m: &MoveView| (u8::from(!unblocks(m, ctx)), cost(m, ctx), left(ctx, m.exp));
    let keys: Vec<(u8, f64, f64)> = ctx.moves.iter().map(key).collect();
    let cmp = |a: &(u8, f64, f64), b: &(u8, f64, f64)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2));
    (0..keys.len()).min_by(|&a, &b| cmp(&keys[a], &keys[b]).then(a.cmp(&b))).expect("the engine asks with two or more moves")
}

/// Does `m` empty an instrument at whose door a unit holds plates?
pub fn unblocks(m: &MoveView, ctx: &CarryCtx) -> bool {
    let lab = ctx.lab;
    let s = &lab.servers.list[m.from];
    !is_storage(lab, m.from) && (s.held > 0 || s.shelved > 0) && lab.carriers.iter().any(|u| u.holding && u.at == m.from)
}

/// `m`'s cost in carrier minutes: the empty and loaded legs, and the minutes the unit would hold
/// the plates at `m.to`'s door.
pub fn cost(m: &MoveView, ctx: &CarryCtx) -> f64 {
    let legs = nearest_free(ctx.lab, ctx.now, &[m.from, m.to], m.from).unwrap_or(0.0) + m.loaded;
    legs.max(ready(m, ctx) - ctx.now)
}

/// When `m.to` could take `m`'s plates in, from planned figures (see the module's step 2).
fn ready(m: &MoveView, ctx: &CarryCtx) -> f64 {
    let lab = ctx.lab;
    if is_storage(lab, m.to) || has_room(lab, m.to, m.plates) {
        return ctx.now;
    }
    let s = &lab.servers.list[m.to];
    let mine = left(ctx, m.exp);
    let queued: f64 = s.queue.iter().filter(|e| left(ctx, e.exp) <= mine).map(|e| e.minutes).sum();
    let pickup = if s.held > 0 { PICKUP_MINUTES } else { 0.0 };
    ctx.now + s.residual(ctx.now) + pickup + queued + travelling(m, ctx)
}

/// Has `node`'s stack a place for `plates` more: the plates waiting there, without those a unit
/// holds at its door, leave room? A hotel's places are its slots its finished plates do not take.
/// Any number when it states neither.
pub(super) fn has_room(lab: &LabState, node: NodeId, plates: u16) -> bool {
    let (ops, shelved) = (&lab.graph.nodes[node].ops, usize::from(lab.servers.list[node].shelved));
    let Some(stack) = ops.hotel.map(|h| h.slots.saturating_sub(shelved)).or(ops.stack) else { return true };
    let queued: usize = lab.servers.list[node].queue.iter().map(|e| usize::from(e.plates)).sum();
    let door: usize = lab.carriers.iter().filter(|u| u.holding && u.at == node).filter_map(|u| u.load).map(|l| usize::from(l.plates)).sum();
    queued.saturating_sub(door) + usize::from(plates) <= stack
}

/// The minutes at `m.to` of the moves on a unit's way there that were asked for before `m`.
fn travelling(m: &MoveView, ctx: &CarryCtx) -> f64 {
    let on_way = ctx.lab.carriers.iter().filter(|u| u.arrives.is_some()).filter_map(|u| u.load);
    on_way.filter(|l| l.to == m.to && before(l, m)).map(|l| l.minutes).sum()
}

/// Was `a` asked for before `b` (ties: the lower experiment, then step)?
fn before(a: &MoveView, b: &MoveView) -> bool {
    a.asked.total_cmp(&b.asked).then(a.exp.cmp(&b.exp)).then(a.step.cmp(&b.step)) == Ordering::Less
}

fn left(ctx: &CarryCtx, exp: ExpId) -> f64 {
    ctx.exps.get(exp).work_remaining
}
