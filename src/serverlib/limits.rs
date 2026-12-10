//! The server's request-size limits. Rocket's default JSON limit is 1 MiB, and an experiment
//! file reaches `/api/simulate` inline — only once it is too big for the browser's WASM
//! (`computeroute.ts` `MAX_WASM_VISITS`, some 4 500 experiments at the Screens preset, about
//! 2.5 MB of JSON). So with the default every file the page routes here was refused with a
//! 413, and even a saved 900-experiment week (1.35 MB) could not be posted.
//!
//! Since issue #62 it also holds the ceiling on runs at once and a local run's wall-clock limit.
//! What a run may ASK for (experiments, instruments, plates, visits) is
//! `parameters::caps`, checked wherever a run starts, not here.

use rocket::data::{Limits, ToByteUnit};
use rocket::figment::Figment;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

/// The largest JSON body a route takes: well past the biggest file the page sends here.
pub const JSON_LIMIT_MIB: u64 = 64;

/// Rocket's defaults, with the JSON limit raised to [`JSON_LIMIT_MIB`].
pub fn limits() -> Limits {
    Limits::default().limit("json", JSON_LIMIT_MIB.mebibytes())
}

/// The configuration the server launches with: `Rocket.toml` and `ROCKET_*` as usual, plus
/// [`limits`].
pub fn figment() -> Figment {
    rocket::Config::figment().merge(("limits", limits()))
}

/// The most simulations the server runs at once (issue #62). Each runs on an OS thread of its
/// own (`simulate.rs`), so without a ceiling every request is one more thread and one more
/// week in memory. A request past it is refused at once, with 503, rather than queued.
pub const MOST_RUNS: usize = 4;

/// How long a LOCAL run may take before its request is answered with 503. The run itself is not
/// stopped (a thread cannot be), so it keeps its place under [`MOST_RUNS`] until it finishes.
/// A cloud run has no ceiling here: it waits on a fleet for as long as its own time budget says.
pub const LOCAL_RUN_LIMIT: Duration = Duration::from_secs(600);

static RUNNING: AtomicUsize = AtomicUsize::new(0);

/// One place under [`MOST_RUNS`], given back when dropped.
pub struct Permit(&'static AtomicUsize);

impl Drop for Permit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A place for one more run, or `None` when [`MOST_RUNS`] are already running.
pub fn permit() -> Option<Permit> {
    take(&RUNNING, MOST_RUNS)
}

/// Counted first, then checked: a place taken past `most` is given back as its `Permit` drops.
fn take(running: &'static AtomicUsize, most: usize) -> Option<Permit> {
    let permit = Permit(running);
    (running.fetch_add(1, Ordering::SeqCst) < most).then_some(permit)
}

/// Why a run on its own thread gave no answer.
#[derive(Debug, PartialEq)]
pub enum Unanswered {
    /// It was still running at the limit.
    TimedOut(Duration),
    /// It panicked.
    Panicked,
}

/// `job` on a thread of its own, waited on for at most `limit` (`None`: as long as it takes).
/// A panic there is reported rather than unwound into the caller.
pub fn on_thread<T: Send + 'static>(limit: Option<Duration>, job: impl FnOnce() -> T + Send + 'static) -> Result<T, Unanswered> {
    let (send, answer) = mpsc::channel();
    std::thread::spawn(move || send.send(job()));
    match limit {
        Some(limit) => answer.recv_timeout(limit).map_err(|e| match e {
            RecvTimeoutError::Timeout => Unanswered::TimedOut(limit),
            RecvTimeoutError::Disconnected => Unanswered::Panicked,
        }),
        None => answer.recv().map_err(|_| Unanswered::Panicked),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ceiling holds: the fifth of four is refused, and a place given back is free again.
    #[test]
    fn a_run_past_the_ceiling_is_refused_until_one_finishes() {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let held: Vec<Permit> = (0..4).map(|_| take(&COUNT, 4).expect("under the ceiling")).collect();
        assert!(take(&COUNT, 4).is_none(), "a fifth run must be refused");
        drop(held);
        assert!(take(&COUNT, 4).is_some(), "every place was given back");
    }

    /// A job still running at the limit is answered as timed out; one that panics as panicked.
    #[test]
    fn a_run_past_its_wall_limit_is_answered_and_a_panic_is_reported() {
        let short = Duration::from_millis(20);
        let slow = on_thread(Some(short), || std::thread::sleep(Duration::from_secs(2)));
        assert_eq!(slow, Err(Unanswered::TimedOut(short)));
        assert_eq!(on_thread(None, || -> u8 { panic!("boom") }), Err(Unanswered::Panicked));
        assert_eq!(on_thread(Some(short), || 7), Ok(7));
    }
}
