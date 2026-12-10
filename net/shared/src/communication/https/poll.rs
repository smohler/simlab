//! The one thing this transport records about itself: when its poll loop last turned
//! (S-155). Its own file because `client.rs` was already at 283 of the 250-line target
//! before it, and a liveness signal is not worth pushing that file to the error threshold.

use crate::liveness::{PollStatus, now_ms};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// A shared stamp the poll loop writes and a heartbeat task reads.
///
/// Atomic and not a `Mutex`: the reader runs concurrently with the loop it is asking about,
/// and a reader that could block that loop would be perturbing what it measures.
#[derive(Clone, Default)]
pub(crate) struct PollClock(Arc<AtomicU64>);

impl PollClock {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The loop turned. Called at the TOP of an iteration rather than after a successful
    /// poll, because a device whose every poll is failing is still trying — a different
    /// fault from one that has stopped, and only the first is visible from here.
    pub(crate) fn note(&self) {
        self.0.store(now_ms(), Ordering::Relaxed);
    }

    /// `interval` travels with the stamp because `POLL_INTERVAL_MS` is per device (S-119),
    /// so a reader cannot assume the cadence without calling a slow device a stuck one.
    pub(crate) fn status(&self, interval: Duration) -> PollStatus {
        PollStatus {
            last_ms: self.0.load(Ordering::Relaxed),
            interval_ms: interval.as_millis() as u64,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 0 means "never polled", and `Heartbeat::verdict` reads it as `Stuck`. A clock that
    /// started at `now` would make every device look healthy the instant it booted.
    #[test]
    fn a_clock_that_has_not_turned_reads_as_never() {
        let clock = PollClock::new();
        assert_eq!(clock.status(Duration::from_millis(1000)).last_ms, 0);
        assert!(!clock.status(Duration::from_millis(1000)).fresh_at(now_ms()));
    }

    /// The interval reported is the one asked for, not the default: a device polling every
    /// 50 ms and one polling every 30 s must not report the same tolerance.
    #[test]
    fn the_reported_interval_is_this_devices_own() {
        let clock = PollClock::new();
        clock.note();
        let status = clock.status(Duration::from_millis(50));
        assert_eq!(status.interval_ms, 50);
        assert!(status.fresh_at(now_ms()), "a poll that just happened is fresh");
    }

    /// A clone shares the stamp — that is the whole point, since the heartbeat task holds
    /// one while the poll loop writes the other.
    #[test]
    fn a_clone_sees_the_same_poll() {
        let clock = PollClock::new();
        let reader = clock.clone();
        clock.note();
        assert_eq!(reader.status(Duration::ZERO).last_ms, clock.status(Duration::ZERO).last_ms);
        assert!(reader.status(Duration::ZERO).last_ms > 0);
    }
}
