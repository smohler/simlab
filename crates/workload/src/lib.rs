//! The workload: the arrival curve, the demand drawn from it, the scheduler-input streams, each
//! experiment's plan (`paths`), the experiment-file protocol, and the lab week.
//!
//! Moved here from `src/{arrivals,demand,streams,periodic,priorities,inputs,labweek}.rs`,
//! `src/sim/paths/` and `src/protocol/` at refactor phase 4 (crates 4); the move was
//! behaviour-preserving. The model crate's modules are re-exported under their old names so the
//! moved code's `crate::graph`, `crate::parameters`, `crate::journal` paths still resolve, and the
//! root crate re-exports every module here at its old path.

pub use simlab_model::{distributions, graph, journal, parameters};

pub mod arrivals;
pub mod demand;
pub mod inputs;
pub mod labweek;
pub mod paths;
pub mod periodic;
pub mod priorities;
pub mod protocol;
pub mod streams;
