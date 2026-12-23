//! prw, priced remaining work: an instrument serves the experiment with the least remaining work,
//! each minute of it priced by how congested its pool is (`pools.rs`).

use super::pools::Pools;
use crate::graph::Graph;
use crate::scheduler::{compose, AdmitCtx, Init, PickCtx, Scheduler, Session};
use rand::RngCore;

/// Priced remaining work. When an instrument frees, the pools' prices are measured (`FLOOR +
/// W_k / max W`, `W_k` a pool's clearing time) and it serves the waiting entry whose experiment
/// has the least key `K_j = sum over pools k of price_k x R_jk`, `R_jk` the planned minutes of the
/// experiment's work in pool k not yet done (steps not yet ready, retrievals and returns
/// included); ties go to the entry that joined first. With one pool, or every pool equally
/// congested, every price is equal and the order is srtf's (SRPT) but for ties; it departs from
/// it only to serve first an experiment whose remaining work lies in idle pools, which can finish
/// without delaying others. A running step is never interrupted.
///
/// Storage admits by least remaining work, unpriced: the gate is asked without the lab's state,
/// so it cannot measure the prices. Routing is the neutral default (earliest start).
#[derive(Debug, Clone, Copy, Default)]
pub struct Prw;

impl Scheduler for Prw {
    fn name(&self) -> &'static str {
        "prw"
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        Box::new(PricedOrder::new(init.graph))
    }
}

/// The priced order, which the priced routers share.
#[derive(Clone)]
pub(crate) struct PricedOrder {
    pub pools: Pools,
}

impl PricedOrder {
    pub fn new(graph: &Graph) -> Self {
        Self { pools: Pools::new(graph) }
    }

    /// The waiting entry of least key at these prices; ties to the one that joined first.
    pub fn least_key(&self, ctx: &PickCtx) -> usize {
        let prices = self.pools.prices(ctx.lab, ctx.now);
        compose::keyed_min(ctx, |_, v, _| prices.key(v))
    }

    /// The backlog's experiment of least remaining work, unpriced; ties to the first submitted.
    pub fn least_work(&self, ctx: &AdmitCtx) -> usize {
        compose::admit_min(ctx, |v, _| v.work_remaining)
    }
}

impl Session for PricedOrder {
    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        self.least_key(ctx)
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        self.least_work(ctx)
    }
}
