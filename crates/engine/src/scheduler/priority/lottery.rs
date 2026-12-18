// Rebuild slice 8: the old `LotteryScheduler` (one ticket draw per experiment at storage
// admission, a refused winner redrawn each pass, and a node draw over a `free_at / 10` penalty)
// is deleted; the event core runs [`Lottery`] below.

use super::super::inputs::{Input, Need};
use super::super::shares::tickets;
use crate::engine::core::{ExpId, ExpView};
use crate::scheduler::{compose, AdmitCtx, Init, PickCtx, Scheduler, Session};
use rand::{Rng, RngCore};

/// Lottery scheduling (Waldspurger and Weihl, "Lottery Scheduling: Flexible Proportional-Share
/// Resource Management", OSDI 1994). Whenever an instrument frees it holds a drawing: one winning
/// ticket is drawn uniformly among the tickets of the DISTINCT experiments with a step waiting
/// there, and its holder is served (its own earliest-queued step, FIFO). An experiment with
/// several plates waiting at one instrument holds its tickets once, and a Multi group is one
/// entry. Over many draws an experiment's share of an instrument's minutes follows its tickets,
/// and any holder has a chance at every draw, so none starves. Storage admission holds the same
/// drawing among the waiting experiments; its winner is SERVED: if it does not fit yet it holds
/// the gate until it does (head-of-line), it is never discarded and redrawn.
///
/// Routing is the neutral default (earliest start). The draws come from the rule's own stream
/// (`scheduler::rng`, run seed plus a salt), so `--seed` changes them and the workload never
/// moves. Stated: no compensation tickets for a client that used only part of its quantum (the
/// paper's optional extension), and a quantum is one step. Needs tickets on every experiment
/// (`inputs::reads`): a file without them is refused by name, a generated run draws them.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lottery;

impl Scheduler for Lottery {
    fn name(&self) -> &'static str {
        "lottery"
    }

    fn needs(&self) -> &'static [(Input, Need)] {
        &[(Input::Tickets, Need::Every)]
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(Draw)
    }
}

/// Stateless: a drawing keeps no book, so the session is the rule.
#[derive(Clone)]
struct Draw;

impl Session for Draw {
    fn pick(&self, ctx: &PickCtx, rng: &mut dyn RngCore) -> usize {
        let held = ctx.waiting.iter().map(|e| (e.exp, tickets(ctx.exps.get(e.exp))));
        let winner = drawn(distinct(held), rng);
        compose::keyed_min(ctx, |e, _, _| if e.exp == winner { 0.0 } else { 1.0 })
    }

    fn admit(&self, ctx: &AdmitCtx, rng: &mut dyn RngCore) -> usize {
        let held = ctx.backlog.iter().map(|&e| (e, tickets(ctx.exps.get(e))));
        let winner = drawn(distinct(held), rng);
        compose::admit_min(ctx, |v: &ExpView, _| if v.id == winner { 0.0 } else { 1.0 })
    }
}

/// Each experiment once, with its tickets, in the order it first appears.
fn distinct(held: impl Iterator<Item = (ExpId, f64)>) -> Vec<(ExpId, f64)> {
    let mut seen = std::collections::HashSet::new();
    held.filter(|(e, _)| seen.insert(*e)).collect()
}

/// One winning ticket among `holders`' tickets: the experiment that holds it.
fn drawn(holders: Vec<(ExpId, f64)>, rng: &mut dyn RngCore) -> ExpId {
    let total: f64 = holders.iter().map(|h| h.1).sum();
    let mut ticket = rng.gen_range(0.0..total);
    for &(exp, held) in &holders {
        if ticket < held {
            return exp;
        }
        ticket -= held;
    }
    holders.last().expect("a drawing among nobody").0
}
