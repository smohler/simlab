//! The priced rules: an experiment's remaining work, each minute priced by how congested the pool
//! of instruments it needs is (`pools.rs`). `prw` orders every queue by it; `ewr` also routes a
//! ready step where inserting it costs least, each entry weighted by the reciprocal of its key.

mod ewr;
mod pools;
mod prw;

pub use ewr::Ewr;
pub use prw::Prw;

#[cfg(test)]
mod ewrtests;
#[cfg(test)]
mod tests;
