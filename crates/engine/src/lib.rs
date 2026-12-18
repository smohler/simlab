//! The engine: the event core (`engine`), the 30 scheduling rules (`scheduler`) and the device
//! transports (`transport`).
//!
//! Moved here from `src/sim/{engine,scheduler,transport}/` at refactor phase 5 (crates 5); the
//! move was behaviour-preserving. `engine::fidelity` is NOT here: it is host orchestration and
//! moved to the root crate (`src/fidelity/`) first. The workload and model crates' modules are
//! re-exported under their old names so the moved code's `crate::graph`, `crate::demand`,
//! `crate::paths`, `crate::inputs` paths still resolve, and the root crate re-exports
//! `engine`, `scheduler` and `transport` from here at their old paths. Features: `profiling`
//! switches on the engine's counters, `cloud` compiles the cloud transport.

pub use simlab_workload::{
    arrivals, demand, distributions, graph, inputs, journal, labweek, parameters, paths,
    periodic, priorities, protocol, streams,
};

/// The timetable vocabulary (`simlab-planning`), re-exported so the engine says `crate::planning`.
pub use simlab_planning as planning;

pub mod engine;
pub mod scheduler;
pub mod transport;
