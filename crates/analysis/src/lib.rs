//! Analysis: the scheduler comparison harness (`benchmark`), the human-readable `report` and the
//! two questions about a lab's size (`sizing`), and one run's figures over several seeds
//! (`spread`).
//!
//! Moved here from `src/analysis/{benchmark,report}/` at refactor phase 6 (crates 6); the move
//! was behaviour-preserving. The engine crate's modules (and, through it, the workload and model
//! crates') are re-exported under their old names so the moved code's `crate::engine`,
//! `crate::scheduler`, `crate::demand` and `crate::parameters` paths still resolve, and the root
//! crate re-exports `benchmark` and `report` from here at their old paths.

pub use simlab_engine::{
    arrivals, demand, distributions, engine, graph, inputs, journal, labweek, parameters, paths,
    periodic, priorities, protocol, scheduler, streams, transport,
};

pub mod benchmark;
pub mod report;
pub mod sizing;
pub mod spread;
