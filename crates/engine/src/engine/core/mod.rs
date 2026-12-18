//! The event core of the rebuilt engine (rebuild slice 5a; ENGINE_PLAN sections 1-2).
//!
//! Every instrument has its own queue, and nothing is booked ahead of the clock (Q1): a
//! ROUTING step picks the instrument when a step becomes ready, the plate joins that
//! instrument's queue after its transit, and the rule's DISCIPLINE picks whom the instrument
//! serves when it frees, in simulated time.
//!
//! - [`entry`]: the job a queue holds, and its join order (the FIFO tie-break).
//! - [`events`]: the internal event heap, earliest first, in the fixed same-instant order.
//! - [`servers`]: one server per node, its state and queue and the stats a rule reads.
//! - [`gate`]: the storage slots and the admission gate (head-of-line, no backfill).
//! - [`progress`]: one experiment's plan as it is carried out: what is ready when (Q8).
//! - [`views`]: what a rule reads: each experiment live, and the lab.
//! - [`port`]: the loop over the internal heap and the `Devices` port; [`run`] is the entry.
//! - `state`: one run's live state, and [`Setup`], what a run is given.
//! - `admission`: storage slots from admission to a plate's return or disposal.
//! - `cells`: a zone's copies, the experiment placed in one by the rule, and its batch limit.
//! - `routing`: candidates, the rule's route, travel and joining a queue.
//! - `hold`: what a completion makes due, and Q3 (hold, park, continue in place).
//! - `dispatch`: the rule's pick at a free instrument, the service, its completion.
//! - `failure`: failures and refusals, drained back through routing.
//! - `record`: the `DotPath`/`ExperimentPath` every report reads.
//! - `snapshot`: a run's whole state at an instant, continued as a run of its own (issue #79).
//!
//! `engine::run` drives it since rebuild slice 5b (the old walk is deleted); `tests/` holds its
//! hand-worked unit tests.

mod admission;
mod carry;
mod cells;
mod derived;
mod dispatch;
pub mod entry;
pub mod events;
pub mod failure;
pub mod gate;
mod hold;
mod ops;
pub mod port;
pub mod progress;
mod record;
mod routing;
pub mod servers;
mod snapshot;
mod state;
pub mod views;
mod window;

pub use entry::{Entry, EntryId, EntryIds, ExpId, Job, NodeId, Visit};
pub use events::{Event, Events, Kind, Order};
pub use gate::{Admission, Asks, Gate, Slots};
pub use progress::{Arrived, Next, Ready, Track};
pub use servers::{Server, ServerState, Servers};
pub use views::{ExpView, Experiments, LabState, Layout, Task};
pub use failure::{FAIL_SEED_SALT, MAX_ATTEMPTS};
pub use port::run;
pub use snapshot::{snapshot_at, Continue, Snapshot};
pub use state::Setup;

#[cfg(test)]
mod tests;
