//! simlab-planning: a lab's day planned before it runs.
//!
//! - [`timetable`]: the plan a run can follow: each instrument's sequence of entries, where each
//!   entry goes, the order experiments are admitted, and planned starts when known. JSON in and
//!   out, so a day is planned once and run many times.
//!
//! The crate depends on nothing else in the workspace (serde and serde_json only), so every layer and the
//! engine can use it, and it compiles to wasm. The engine depends on it: its job vocabulary
//! ([`Visit`]) is defined here and re-exported at its old path, `engine::core::Visit`.

pub mod timetable;

pub use timetable::{Key, Planned, Timetable, Visit};
