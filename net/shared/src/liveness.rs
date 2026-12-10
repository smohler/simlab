//! What a device says about itself while nobody is giving it work (S-155).
//!
//! TWO facts, not one, because one cannot tell the failures apart. `reported_ms` is when the
//! database last heard from the container; `poll` is when that container's own work loop
//! last turned. A stopped container stops reporting. A container whose loop is stuck keeps
//! reporting, with a `last_ms` that does not advance. A single "last seen" number reads
//! those two as the same event — and reads an idle device as either one.
//!
//! Here rather than in `models/workflow/statedb.rs` beside `DeviceCapabilities`: that file
//! is at 296 lines, and `net/shared` already spells `TaskStatus` in four places, so a fifth
//! home for a vocabulary is the thing to avoid. Liveness is one concept and this is its one
//! file.

use serde::{Deserialize, Serialize};

/// Milliseconds since the Unix epoch. 0 if the clock is before it, which no container's is.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// What a transport can say about its OWN polling. Reported by the loop that polls, so a
/// reporter running beside a stuck loop cannot fake it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PollStatus {
    /// Epoch milliseconds at the top of the most recent poll; 0 before the first one.
    pub last_ms: u64,
    /// Real milliseconds this transport waits between polls. It travels with the stamp
    /// because "stuck" is only meaningful against how often this device polls at all —
    /// `POLL_INTERVAL_MS` is per-device (S-119), so a reader cannot assume the cadence.
    pub interval_ms: u64,
}

impl PollStatus {
    /// Is a poll this old still consistent with a loop that is turning? The failure being
    /// detected is a loop that has STOPPED, and calling a device with one slow poll stuck is
    /// the same defect facing the other way.
    pub fn fresh_at(&self, now_ms: u64) -> bool {
        self.last_ms > 0 && now_ms.saturating_sub(self.last_ms) <= self.stale_after_ms()
    }

    /// Two of this device's OWN poll intervals, plus one reporter cadence — because the
    /// freshest stamp a reader can possibly see was already taken up to one cadence ago.
    /// Without that term a device polling faster than it reports reads `Stuck` while polling
    /// perfectly, and S-119 makes `POLL_INTERVAL_MS` per-device precisely so it can be
    /// lowered below `REPORT_INTERVAL_MS`. A loop that has genuinely stopped crosses any
    /// fixed bound, so the slack costs detection nothing.
    fn stale_after_ms(&self) -> u64 {
        REPORT_INTERVAL_MS + 2 * self.interval_ms
    }
}

/// How often a device reports. Independent of `POLL_INTERVAL_MS` — a reporter tied to the
/// poll interval would report every 50 ms for a device the host tuned down that far. What
/// keeps the two consistent is `stale_after_ms`, which carries this cadence as slack.
pub const REPORT_INTERVAL_MS: u64 = 2_000;

/// How long a reader waits before calling a device `Silent`. Three missed reports, not one:
/// a single dropped PUT is not a dead container.
pub const DEFAULT_SILENT_AFTER_MS: u64 = 3 * REPORT_INTERVAL_MS;

/// What a device PUTs. Deliberately has NO time field: the database stamps `reported_ms`
/// from its own clock, so a container with a skewed clock has no way to report itself alive
/// forever — it cannot name a time at all, only describe its own loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub poll: Option<PollStatus>,
}

/// One row of a liveness read: whose heartbeat it is, and the heartbeat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceBeat {
    pub client_id: String,
    pub beat: Heartbeat,
}

/// One device's liveness as a reader sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heartbeat {
    /// When the DATABASE recorded this report — its clock, never the device's. A device
    /// with a wrong clock would otherwise be able to report itself alive forever.
    pub reported_ms: u64,
    /// `None` from a device whose transport does not poll for work. Not a fault: the
    /// honest answer for a pushed transport, and distinguishable from a stale poll.
    pub poll: Option<PollStatus>,
}

impl Heartbeat {
    /// The three states a reader has to tell apart, as one answer.
    pub fn verdict(&self, now_ms: u64, silent_after_ms: u64) -> Liveness {
        if now_ms.saturating_sub(self.reported_ms) > silent_after_ms {
            return Liveness::Silent;
        }
        match self.poll {
            Some(poll) if !poll.fresh_at(now_ms) => Liveness::Stuck,
            _ => Liveness::Polling,
        }
    }
}

/// What a device is, from the outside. `Silent` is the container gone or wedged whole;
/// `Stuck` is the one that matters and the one nothing could see before S-155 — a process
/// that is up and reporting while its work loop has stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Liveness {
    Polling,
    Stuck,
    Silent,
}

impl Liveness {
    pub fn as_str(self) -> &'static str {
        match self {
            Liveness::Polling => "POLLING",
            Liveness::Stuck => "STUCK",
            Liveness::Silent => "SILENT",
        }
    }
}

#[cfg(test)]
#[path = "liveness_test.rs"]
mod tests;
