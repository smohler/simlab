//! ldr, lasting-delay routing: a ready step goes where its experiment's result can come soonest,
//! plus the delay it causes to the experiments of the entries it overtakes, counting only the part
//! of each delay expected to reach that experiment's result and to last.

use super::history::{History, Out};
use super::lasting::{Insertion, Item};
use super::lookup::Lookup;
use super::pools::Keys;
use super::prw::PricedOrder;
use super::reach::{reach, Rates};
use crate::engine::core::{Entry, ExpId, ExpView, NodeId};
use crate::graph::STORAGE_TRAITS;
use crate::scheduler::{AdmitCtx, Candidate, Init, PickCtx, RouteCtx, Scheduler, Served, Session};
use rand::RngCore;

/// Lasting-delay routing. Queues are served in prw's order. When a step e is ready, for each
/// candidate i the starts of its queue are worked out in that order, from when i can start
/// something new (with the work travelling there ahead, in the hours each may start), without e
/// and with e inserted after every entry of key at most its own: e's start `s'_e` and each queued
/// entry's delay `d_x`. The cost is `max(s'_e + p_e, G_e - l_e) + sum over x of d_x x reach_x x
/// persist_x`:
/// - `G_e`: the latest bound on e's experiment's completion set by its other entries out
///   (queued, at their start in prw's order there; in service, from its start), each bound being
///   start + minutes + tail, the tail the longest chain of planned minutes after the step; `l_e`
///   e's own tail.
/// - REACH: x's experiment completes no earlier than the larger of x's bound and `G_x`; the margin
///   between them is normal, of mean `mu_x = G_x - (s_x + p_x + l_x)` and variance
///   `p_x u_x (gamma^2 + p_x lambda_x)` (`u_x` the waits of x and of the entry setting `G_x`,
///   `gamma^2` the spread of realised over planned minutes at i's pool), and reach is the expected
///   share of `d_x` that raises the larger (1 with no `G_x`, or for a storage visit).
/// - PERSISTENCE: an entry of smaller key arriving before x starts may go elsewhere and win the
///   delay back; such arrivals are Poisson at the rate measured over the last 256 entries that
///   joined the pool's queues, of key now below `K_x`, per minute per candidate, and the delay
///   lasts with `exp(-lambda (s'_x - now))`. The part of a delay beyond `p_e` at an instrument
///   that keeps hours of its own is closed time, and is not discounted by persistence.
///
/// What is in service ends, as far as the rule knows, after the mean `(ratio - elapsed) x planned`
/// over the realised over planned ratios seen at the pool above its elapsed share (its planned
/// remainder with fewer than eight). The step goes to the least cost; ties to the earliest start,
/// then the lowest id. With reach and persistence 1 and no `G_e` the cost is the rise in the sum of
/// completion times there; with equal minutes and keys it routes as earliest start. Storage
/// admits as prw.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ldr;

impl Scheduler for Ldr {
    fn name(&self) -> &'static str {
        "ldr"
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        let order = PricedOrder::new(init.graph);
        let history = History::new(&order.pools, init.graph, init.now);
        Box::new(Lasting { order, history })
    }
}

#[derive(Clone)]
struct Lasting {
    order: PricedOrder,
    history: History,
}

impl Session for Lasting {
    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        Decision::new(self, ctx).route()
    }

    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        self.order.least_key(ctx)
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        self.order.least_work(ctx)
    }

    fn on_enqueue(&mut self, entry: &Entry, at: NodeId, exp: &ExpView) {
        self.history.joined(entry, at, exp, &self.order.pools);
    }

    fn on_start(&mut self, entry: &Entry, at: NodeId, now: f64) {
        self.history.started(entry, at, now);
    }

    fn on_complete(&mut self, served: &Served) {
        self.history.ended(served);
    }

    fn on_withdraw(&mut self, entry: &Entry, _at: NodeId, _now: f64) {
        self.history.withdrawn(entry);
    }

    fn on_leave(&mut self, exp: ExpId, _now: f64) {
        self.history.left(exp);
    }
}

/// A candidate as a delay there is discounted: the routed step's minutes there, the spread of
/// realised over planned minutes at its pool, and whether it keeps hours of its own.
#[derive(Debug, Clone, Copy)]
struct There {
    minutes: f64,
    spread: f64,
    closes: bool,
}

/// One routing: what it reads off the lab, and the rate of overtaking arrivals at the pool.
struct Decision<'a> {
    look: Lookup<'a>,
    rates: Rates,
}

impl<'a> Decision<'a> {
    fn new(rule: &'a Lasting, ctx: &'a RouteCtx<'a>) -> Self {
        let (pools, history) = (&rule.order.pools, &rule.history);
        let keys = Keys::new(pools.prices(ctx.lab, ctx.now), ctx.exps);
        let step = ctx.exp.plan.steps.get(usize::from(ctx.step)).filter(|_| !ctx.visit.pinned());
        let pool = step.map_or(pools.of(STORAGE_TRAITS, None), |s| pools.of(s.class, s.instrument_type.as_deref()));
        let joined = pool.into_iter().flat_map(|p| history.joined[p].iter()).map(|j| keys.prices().priced(&j.remaining)).collect();
        let since = pool.map_or(history.opened, |p| history.since(p));
        let rates = Rates::new(joined, since, ctx.now, ctx.candidates.len());
        Self { look: Lookup::new(ctx, history, keys), rates }
    }

    /// The candidate of least cost; ties to the earliest start, then the lowest id.
    fn route(&self) -> NodeId {
        let cands = self.look.ctx.candidates;
        let costs: Vec<f64> = cands.iter().map(|c| self.cost(c)).collect();
        let order = |a: usize, b: usize| costs[a].total_cmp(&costs[b]).then(cands[a].start_est.total_cmp(&cands[b].start_est)).then(cands[a].node.cmp(&cands[b].node));
        cands[(1..cands.len()).fold(0, |best, i| if order(i, best).is_lt() { i } else { best })].node
    }

    /// The lasting-delay cost of routing the step to `c`.
    fn cost(&self, c: &Candidate) -> f64 {
        let (look, ctx) = (&self.look, self.look.ctx);
        let queue = look.queue(c.node);
        let routed = Item { key: look.keys.of(ctx.exp.id), minutes: c.minutes, avail: ctx.now + c.transit, hours: look.hours(c.node, ctx.exp.id) };
        let items: Vec<Item> = queue.iter().map(|q| q.0).collect();
        let insertion = Insertion::new(look.free(c.node), &items, routed);
        let bound = self.group(ctx.exp.id, None).map_or(f64::NEG_INFINITY, |(g, _)| g - look.tail(ctx.exp.id, ctx.step));
        let at = There { minutes: c.minutes, spread: look.history.spread(c.node), closes: ctx.lab.graph.nodes[c.node].ops.hours.is_some_and(|h| !h.always_open()) };
        let share = |i: usize, d: f64| self.share((queue[i].1, insertion.before[i], insertion.delayed(i)), d, at);
        insertion.cost(c.minutes, bound, share)
    }

    /// The part of `d`, the delay of queued `x` (starting at `s` without the routed step, `s2`
    /// with it) at a candidate, expected to reach its experiment's result and to last.
    fn share(&self, (x, s, s2): (&Entry, f64, f64), d: f64, at: There) -> f64 {
        let rate = self.rates.rate(self.look.keys.of(x.exp));
        let reach = if x.pinned() { 1.0 } else { self.reach(x, s, d, rate, at.spread) };
        let persist = (-rate * (s2 - self.look.ctx.now)).exp();
        let lasting = if at.closes { persist * d.min(at.minutes) + (d - at.minutes).max(0.0) } else { persist * d };
        reach * lasting / d
    }

    /// The reach of delay `d` to `x`'s experiment, `x` starting at `s` without it.
    fn reach(&self, x: &Entry, s: f64, d: f64, rate: f64, spread: f64) -> f64 {
        let Some((g, wait)) = self.group(x.exp, Some(x)) else { return 1.0 };
        let mu = g - (s + x.minutes + self.look.tail(x.exp, x.step));
        let waits = (s - self.look.ctx.now).max(0.0) + wait;
        reach(d, mu, (x.minutes * waits * (spread + x.minutes * rate)).sqrt())
    }

    /// The latest bound on `exp`'s completion set by its entries out (`skip` apart), and the wait
    /// of the entry that sets it; `None` when no other entry is out.
    fn group(&self, exp: ExpId, skip: Option<&Entry>) -> Option<(f64, f64)> {
        let look = &self.look;
        let out = look.history.out.get(&exp)?.iter().filter(|o| skip.is_none_or(|x| x.id != o.id));
        let bound = |o: &Out| {
            let start = o.started.unwrap_or_else(|| look.start_at(exp, o));
            (start + o.minutes + look.tail(exp, o.step), (start - look.ctx.now).max(0.0))
        };
        out.map(bound).max_by(|a, b| a.0.total_cmp(&b.0))
    }
}
