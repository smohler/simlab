//! ewr, experiment-weighted routing: a ready step goes where inserting it costs least, each
//! waiting entry weighted by the reciprocal of its experiment's key (prw's priced remaining work).

use super::pools::Keys;
use super::prw::PricedOrder;
use crate::engine::core::NodeId;
use crate::scheduler::{AdmitCtx, Candidate, Init, PickCtx, RouteCtx, Scheduler, Session};
use rand::RngCore;

/// Experiment-weighted insertion routing. Every entry x weighs `w_x = 1 / K_x`, `K_x` its
/// experiment's priced remaining work (prw's key), and every queue is served in prw's order.
/// When a step becomes ready, for each candidate i: the work routed there and still travelling
/// counts as ahead of it, then the waiting entries of key at most its own `K_e`; it would start
/// at `S_i`, after those and after any entry of larger key that starts before it arrives, and not
/// before it arrives; `J_i` are the entries of larger key it would then precede. Its cost is
/// `S_i + p_ie + p_ie x sum over J_i of K_e / K_x`, `p_ie` its minutes there: the rise in the
/// weighted sum of completion times, times `K_e`, if nothing further arrives. The step goes to
/// the least cost; ties to the earliest start as fcfs counts it, then the lowest id.
///
/// With every key equal and equal minutes the cost is the start after all the work there plus the
/// step's own minutes, so with no transit it routes as earliest start does. Storage admits as prw.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ewr;

impl Scheduler for Ewr {
    fn name(&self) -> &'static str {
        "ewr"
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        Box::new(Weighted(PricedOrder::new(init.graph)))
    }
}

#[derive(Clone)]
struct Weighted(PricedOrder);

impl Session for Weighted {
    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        let keys = Keys::new(self.0.pools.prices(ctx.lab, ctx.now), ctx.exps);
        let mine = keys.prices().key(ctx.exp);
        least(ctx.candidates, |c| cost(&keys, mine, ctx, c, ctx.now + c.transit))
    }

    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        self.0.least_key(ctx)
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        self.0.least_work(ctx)
    }
}

/// ewr's cost of the routed step (key `mine` at `keys`' prices) on `c`, the step arriving there
/// at `arrive` (ewr's own routing: `now + transit`): its insertion into `c`'s queue in prw's
/// order, after what is in service and what travels there (see [`insertion`]).
pub(crate) fn cost(keys: &Keys, mine: f64, ctx: &RouteCtx, c: &Candidate, arrive: f64) -> f64 {
    let server = &ctx.lab.servers.list[c.node];
    let mut queue: Vec<(f64, f64)> = server.queue.iter().map(|e| (keys.of(e.exp), e.minutes)).collect();
    queue.sort_by(|a, b| a.0.total_cmp(&b.0));
    let free = ctx.now + c.residual + server.inbound_minutes;
    insertion(&queue, free, arrive, (mine, c.minutes)).cost
}

/// The candidate of least `cost`; ties to the earliest start, then the lowest id.
fn least(candidates: &[Candidate], cost: impl Fn(&Candidate) -> f64) -> NodeId {
    let costs: Vec<f64> = candidates.iter().map(cost).collect();
    let order = |a: usize, b: usize| costs[a].total_cmp(&costs[b]).then(candidates[a].start_est.total_cmp(&candidates[b].start_est)).then(candidates[a].node.cmp(&candidates[b].node));
    candidates[(1..candidates.len()).fold(0, |best, i| if order(i, best).is_lt() { i } else { best })].node
}

/// Where an entry would start and what inserting it there costs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Insertion {
    pub start: f64,
    pub cost: f64,
}

/// Inserting an entry of key `mine` and `minutes` into `queue` (`(key, minutes)` in prw's order:
/// by key, ties in join order), on an instrument that can start it at `free` (after what is in
/// service and what is travelling there), the entry arriving at `arrive`.
pub fn insertion(queue: &[(f64, f64)], free: f64, arrive: f64, (mine, minutes): (f64, f64)) -> Insertion {
    let ahead: f64 = queue.iter().filter(|q| q.0 <= mine).map(|q| q.1).sum();
    let behind: Vec<(f64, f64)> = queue.iter().copied().filter(|q| q.0 > mine).collect();
    let (mut start, mut passed) = (free + ahead, 0);
    while start < arrive && passed < behind.len() {
        start += behind[passed].1;
        passed += 1;
    }
    let start = start.max(arrive);
    let overtaken: f64 = behind[passed..].iter().map(|q| mine / q.0).sum();
    Insertion { start, cost: start + minutes + minutes * overtaken }
}
