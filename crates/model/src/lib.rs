//! The facility model: timing distributions (and how to draw and average them), the parameter set,
//! and the instrument graph built from it.
//!
//! Moved here from `src/sim/{distributions,sampling,moments}.rs`, `src/sim/parameters/` and
//! `src/sim/graph/` at refactor phase 3 (crates 3); the move was behaviour-preserving. The
//! journal is re-exported as `journal` so the moved code's `crate::journal::say` still resolves,
//! and the root crate re-exports `distributions`, `graph` and `parameters` at their old paths.

pub use simlab_journal as journal;

pub mod distributions;
pub mod graph;
pub mod moments;
pub mod parameters;
pub mod sampling;
