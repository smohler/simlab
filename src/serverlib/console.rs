//! `GET /api/console` — what THIS process has printed (S-171).
//!
//! The CLI half of the Logs view, and a peer of [`super::logs`] rather than a second view of it.
//! That one asks the fleet's Postgres archive what a run's CONTAINERS said; this one answers from
//! [`crate::journal`], in memory, about the host — so it works with `docker ps` empty, it answers
//! for a LOCAL run too, and it costs a mutex.
//!
//! A GET with a cursor, like [`super::progress`]: it asks about this process, of which there is
//! one. `since` is the `next` from the previous answer, so a tail returns only new lines; omitting
//! it reads from the oldest line still held.
//!
//! An empty answer is a 200 with `lines: []`, never an error — a process that has printed nothing
//! yet is the normal state before the first run, and `next` is what a poller resynchronises on.

use crate::journal;
use rocket::serde::json::Json;

pub use journal::Tail;

/// The lines after `since`, oldest first. Truncation is in the answer, not hidden: `from` greater
/// than the `since` asked for is the count of lines the bound discarded before this poll arrived.
pub fn console_impl(since: usize) -> Json<Tail> {
    Json(journal::tail(since))
}

#[cfg(test)]
#[path = "consoletests.rs"]
mod tests;
