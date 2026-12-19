pub use simlab_journal as journal;

pub mod profiling;

// The analysis subsystem and the simulation core live in the
// `simlab-analysis`/`-model`/`-workload`/`-engine` crates, but their paths are part of the established
// API: re-exported here so `crate::benchmark`, `simlab::graph`, `simlab::scheduler`,
// and the rest resolve unchanged for every existing caller.
pub use simlab_analysis::{benchmark, report, sizing, spread};
pub use simlab_engine::{engine, planning, scheduler, transport};
/// The CP-SAT planner, with the `cpsat` feature (it links OR-tools).
#[cfg(feature = "cpsat")]
pub use simlab_planning_cpsat as planning_cpsat;
pub use simlab_model::{distributions, graph, parameters};
pub use simlab_workload::{
    arrivals, demand, inputs, labweek, paths, periodic, priorities, protocol, streams,
};

#[cfg(feature = "server")]
pub mod serverlib;

// The orchestration kernel under `net/` is reached over a JSON/subprocess
// boundary, not by linking: `simlab::fidelity` writes the submission, spawns the
// bridge and reads a record back. So there is no `simlab_shared` /
// `simlab_orchestrator` re-export here any more, and no `net` feature — this is
// what makes it impossible to compile tokio/axum/nats into `simlab` by accident.
pub mod fidelity;
