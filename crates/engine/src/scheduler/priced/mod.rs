//! The priced rules: an experiment's remaining work, each minute priced by how congested the pool
//! of instruments it needs is (`pools.rs`). `prw` orders every queue by it.

mod pools;
mod prw;

pub use prw::Prw;

#[cfg(test)]
mod tests;
