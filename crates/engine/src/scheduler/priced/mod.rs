//! The priced rules: an experiment's remaining work, each minute priced by how congested the pool
//! of instruments it needs is (`pools.rs`). `prw` orders every queue by it; `ewr` also routes a
//! ready step where inserting it costs least, each entry weighted by the reciprocal of its key;
//! `ldr` routes by the delay an insertion causes that reaches an experiment's result and lasts
//! (`lasting.rs` the arithmetic, `reach.rs` its factors, `history.rs` what it learns of the run).

mod ewr;
mod history;
mod lasting;
mod ldr;
mod lookup;
mod pools;
mod prw;
mod reach;

pub use ewr::Ewr;
pub use ldr::Ldr;
pub use prw::Prw;
/// What `mixed` (`carrier/mixed.rs`) reuses: prw's order, the keys, and ewr's cost of a candidate.
pub(crate) use ewr::cost as ewr_cost;
pub(crate) use pools::Keys;
pub(crate) use prw::PricedOrder;

#[cfg(test)]
mod ewrtests;
#[cfg(test)]
mod ldrtests;
#[cfg(test)]
mod tests;

use crate::engine::core::{ExpId, Experiments, LabState};

/// `f` given each experiment's weight at the instant `lab` stands at `now`, as ewr weighs an
/// entry: the reciprocal of its experiment's key `K_j` (prw's priced remaining work, at the pools'
/// prices now); 0 for an experiment with no work left, which nothing it waits for can delay.
pub(crate) fn weighing<R>(lab: &LabState, exps: &Experiments, now: f64, f: impl FnOnce(&dyn Fn(ExpId) -> f64) -> R) -> R {
    let pools = pools::Pools::new(lab.graph);
    let keys = pools::Keys::new(pools.prices(lab, now), exps);
    f(&|exp| match keys.of(exp) {
        k if k > 0.0 => 1.0 / k,
        _ => 0.0,
    })
}
