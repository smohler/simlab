//! `GET /api/progress` — what a cloud run is doing WHILE it runs (S-164).
//!
//! A READ, like [`super::logs`], and cheaper than that one: the numbers are already in this
//! process (`transport::progress`), so nothing is spawned, no container is touched and no
//! Postgres is opened. Which is what makes it safe to poll every second for 22 hours.
//!
//! It is a GET with no body on purpose. The other three routes take the `params` blob because
//! they DO something with a facility; this one asks what the run in this process is doing, and
//! there is one of those. A params blob here would invite the caller to believe it selects
//! among several.
//!
//! `null` means no cloud run has armed a record in this process — never "the run is idle". A
//! run that has submitted nothing yet answers with zeroes, which is a different fact.

use crate::transport::progress;
use rocket::serde::json::Json;

pub use progress::Snapshot;

/// The current record, or `null`. `graph` travels only when asked: the facility does not change
/// mid-run, so a poller needs it once, and a 216-instrument edge matrix is ~370 kB.
pub fn progress_impl(graph: bool) -> Json<Option<Snapshot>> {
    Json(progress::snapshot(graph))
}

#[cfg(test)]
#[path = "progresstests.rs"]
mod tests;
