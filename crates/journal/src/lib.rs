//! The host's own run output, kept where something other than a terminal can read it (S-171).
//!
//! Every line here is ALSO printed, from the same call: [`say`] writes stderr first and records
//! second, so the terminal keeps every byte it showed before this module existed, and the two
//! cannot drift. Nothing is CAPTURED — no fd is redirected and no child's output is read — so a
//! line reaches the journal only by being written through here, and what is missing is missing on
//! purpose (see the exclusions below).
//!
//! A SIBLING of `transport::progress` (in the engine crate) rather than a `lines` field on it, for three
//! reasons. Lifetime: progress is per-run and `Cloud::new` REPLACES the whole record, so a line
//! written by one run would vanish when the next armed, while a log line's whole value is that it
//! outlives the run that wrote it. Reach: only a cloud run arms progress, and a local run's
//! warnings still have to land somewhere. Rule: that module counts device-reported facts only, and
//! a stderr line is the host talking about itself.
//!
//! NOT journaled, each because journaling it would make the record worse: the engine's `\r`
//! progress ticker (`eprint!` fragments, not lines — 900 of them rewriting one line), every
//! `profiling` report (off in each shipped build), and `main.rs`'s own report block (`dispatch.rs`, `cli/output.rs`
//! — children of the binary, which no server links, so journaling them would fill the CLI's
//! journal, which already has a terminal, and leave the serving process's empty).
//!
//! Moved from `src/journal/` into this crate at refactor phase 2 (crates 2); the move was
//! behaviour-preserving. The root crate re-exports it as `simlab::journal`, so `crate::journal::say`
//! keeps resolving everywhere.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

/// Lines kept, matching `logs.ts`'s `MAX_ROWS`: a live DOM cannot take an unbounded archive, and
/// the browser discards the rest anyway. A truncation is reported, never silent — [`Tail::from`].
pub const KEEP: usize = 500;

/// A bounded ring of lines that knows how many it has forgotten.
///
/// The behaviour lives on the type rather than in the static so it can be tested: one process
/// serves the whole suite, so a claim about the global slot is a claim about other tests' runs
/// too. `transport::progress` splits the same way and for the same reason.
pub struct Journal {
    lines: VecDeque<String>,
    wrote: usize,
}

/// One poll's answer: the lines after a cursor, and where they honestly start.
#[derive(Debug, serde::Serialize)]
pub struct Tail {
    pub lines: Vec<String>,
    /// Global index of `lines[0]`. GREATER than the `since` that was asked for means the bound
    /// discarded `from - since` lines before this poll arrived. That is the truncation said out
    /// loud: without it a cut reads as a short run.
    pub from: usize,
    /// Cursor for the next poll, which is also how many lines this process has ever written.
    /// Always equals `from + lines.len()`.
    pub next: usize,
}

impl Journal {
    pub const fn new() -> Self {
        Self { lines: VecDeque::new(), wrote: 0 }
    }

    /// The counter moves BEFORE the push, so `wrote >= lines.len()` holds even if the allocation
    /// panics — which is what keeps [`Journal::oldest`] from underflowing.
    pub fn push(&mut self, line: String) {
        self.wrote += 1;
        self.lines.push_back(line);
        while self.lines.len() > KEEP {
            self.lines.pop_front();
        }
    }

    /// Global index of the oldest line still held.
    fn oldest(&self) -> usize {
        self.wrote - self.lines.len()
    }

    /// Lines from `since` on, clamped to what survived the bound. A `since` past the end answers
    /// empty rather than erroring: a caller holding a cursor from a previous process is not wrong
    /// to ask, it is just early.
    pub fn tail(&self, since: usize) -> Tail {
        let from = since.clamp(self.oldest(), self.wrote);
        let kept = self.lines.iter().skip(from - self.oldest());
        Tail { lines: kept.cloned().collect(), from, next: self.wrote }
    }
}

impl Default for Journal {
    fn default() -> Self {
        Self::new()
    }
}

static JOURNAL: Mutex<Journal> = Mutex::new(Journal::new());

/// Print AND record, from one call. The order is load-bearing in one direction only: stderr goes
/// first, so nothing about this module can cost the terminal a line it used to show.
///
/// A poisoned lock is recovered rather than skipped ([`PoisonError::into_inner`]) — the only
/// panic that can poison it is an allocation failure inside [`Journal::push`], which leaves the
/// ring perfectly readable, and dropping every later line over it would be the larger fault.
pub fn say(line: String) {
    eprintln!("{line}");
    let mut journal = JOURNAL.lock().unwrap_or_else(PoisonError::into_inner);
    journal.push(line);
}

/// What this process has said since `since`. Cheap on purpose: the lines are already here, so no
/// container, no Postgres and no file is touched, which is what makes it safe to tail every second.
pub fn tail(since: usize) -> Tail {
    JOURNAL.lock().unwrap_or_else(PoisonError::into_inner).tail(since)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
