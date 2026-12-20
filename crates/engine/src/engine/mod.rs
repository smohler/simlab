mod bounds;
pub mod byexperiment;
pub mod bystep;
mod carryuse;
mod dayplan;
// The event core of the rebuilt engine (rebuild slice 5a, ENGINE_PLAN 1): entities, the event
// model and the loop (`core::run`). `run` drives it since slice 5b, which deleted the old walk
// (`flight.rs` and `paths::Job`).
pub mod core;
mod helpers;
#[cfg(all(feature = "profiling", not(target_arch = "wasm32")))]
pub(crate) mod profiling;
mod runner;
#[doc(hidden)]
pub mod types;

#[cfg(test)]
mod tests;

// Re-export public API
#[cfg(all(feature = "profiling", not(target_arch = "wasm32")))]
pub use profiling::print_engine_profile;
pub use helpers::experiment_seed;
pub use runner::{run, run_with_clock, run_with_devices, snapshot, Drift};
pub use self::core::{Continue, Snapshot};
pub use byexperiment::{EntryResult, ResultTimes};
pub use bystep::StepResult;
pub use carryuse::{CarrierUse, Carriers, HotelUse, PerExperiment};
pub use dayplan::DayPlan;
pub use types::{BatchFill, Breakdown, ClassUse, OperatorUse, Deadlines, Outcome, Results, TimeSensitive, TypeUse};
