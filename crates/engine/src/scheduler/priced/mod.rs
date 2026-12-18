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

#[cfg(test)]
mod ewrtests;
#[cfg(test)]
mod ldrtests;
#[cfg(test)]
mod tests;
