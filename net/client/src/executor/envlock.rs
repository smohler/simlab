//! The ONE lock over the process environment for this module's tests (S-159).
//!
//! `FAIL_RATE`, `SEED`, `DOWNTIME` and `TIME_FACTOR` are spin-up parameters the fleet
//! manifest writes into the container, and cargo runs every test in this crate as threads of
//! ONE process. So a test that sets one is mutating a global its siblings read: MEASURED
//! 2026-09-05, `task_runner_test::test_default_trait` failed with `left: 0.29411766, right:
//! 0.0` — `0.5 * 10/17`, `failure::split`'s task share of the `FAIL_RATE=0.5` that
//! `failure_test` sets and removes — then passed 6 of 6 re-runs alone and passed under
//! `--test-threads=1`.
//!
//! Preferred over this lock, and done first: take the value as a PARAMETER. `duration::split`,
//! `duration::real_delay` and `TaskRunner::factor` all do, so their tests need nothing from
//! here. What is left are the tests OF the loaders — the ones whose subject is the env read
//! itself — and every one of them holds this for its whole body, readers included: a reader
//! that does not hold it is exactly the shape of the failure above.

use std::sync::{Mutex, MutexGuard};

static ENV: Mutex<()> = Mutex::new(());

/// Take it, poison and all. A test that panicked while holding it left a variable set, and the
/// next holder's own `set_var`/`remove_var` is what corrects that — refusing on the poison flag
/// would turn one real failure into a whole red suite.
pub(super) fn acquire() -> MutexGuard<'static, ()> {
    ENV.lock().unwrap_or_else(|e| e.into_inner())
}
