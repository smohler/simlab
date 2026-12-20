//! simlab-planning: a lab's day planned before it runs.
//!
//! - [`timetable`]: the plan a run can follow: each instrument's sequence of entries, where each
//!   entry goes, the order experiments are admitted, and planned starts when known. JSON in and
//!   out, so a day is planned once and run many times.
//! - [`problem`]: the day (or the rest of one, from a run's state) as a problem: its operations,
//!   where each may run and for how long, the precedence and transit between them; and the
//!   [`Planner`] that answers one with a timetable.
//! - [`check`]: does a timetable satisfy its problem ([`Problem::check`], [`Violation`])?
//! - [`figures`]: when a timetable says each experiment ends ([`Problem::planned_ends`]).
//! - [`insertion`]: a followed plan repaired at a failure by moving only the failed instrument's
//!   work, each entry to where inserting it costs least ([`Insertion`], a [`Planner`]).
//!
//! The crate depends on nothing else in the workspace (serde and serde_json only), so every layer and the
//! engine can use it, and it compiles to wasm. The engine depends on it: its job vocabulary
//! ([`Visit`]) is defined here and re-exported at its old path, `engine::core::Visit`, and it
//! builds a [`Problem`] from a run.

pub mod check;
pub mod figures;
pub mod insertion;
pub mod problem;
pub mod timetable;

pub use check::Violation;
pub use insertion::Insertion;
pub use problem::{After, Budget, Op, Planner, Problem, Status};
pub use timetable::{Key, Planned, Timetable, Visit};

#[cfg(test)]
mod checktests;
