//! Tests for [`super::duration`]. The arithmetic only — the wiring (that `execute_task`
//! actually sleeps the assigned time) is pinned in `task_runner_test.rs`, which since S-159
//! injects the factor and writes no variable at all.
//!
//! `DOWNTIME` is the one variable this module needs, and the one test that needs it holds
//! [`super::envlock`] for its whole body.

#[cfg(test)]
mod tests {
    use super::super::duration::*;

    /// The host's simulated minutes, scaled by the ONE conversion. A device that drew
    /// its own delay (it used to: `rng.gen_range(3..=15)` seconds) makes every
    /// distributed timing incomparable with the in-process run it reproduces.
    #[test]
    fn the_assigned_duration_scales_by_the_time_factor() {
        let delay = real_delay(r#"{"duration_min":30,"transit_min":4.5}"#, 2.0);
        assert_eq!(delay, Some(std::time::Duration::from_millis(60)));
    }

    /// S-57/S-58: `DOWNTIME` is simulated minutes, scaled by the same one conversion — the
    /// host books the same window in its own minutes. The only test that writes `DOWNTIME`,
    /// which is not on its own enough: `TaskRunner::new()` READS it, so the lock is what keeps
    /// the write off a sibling that is building a runner (S-159).
    #[test]
    fn the_downtime_window_is_simulated_minutes_at_this_devices_factor() {
        let _env = super::super::envlock::acquire();
        unsafe { std::env::set_var("DOWNTIME", "500") };
        assert_eq!(downtime_window(2.0), Some(std::time::Duration::from_secs(1)));
        unsafe { std::env::set_var("DOWNTIME", "0") };
        assert_eq!(downtime_window(2.0), None, "a zero window is no wait at all");
        unsafe { std::env::remove_var("DOWNTIME") };
        assert_eq!(downtime_window(2.0), None, "an unset DOWNTIME must not invent one");
    }

    /// Nothing assigned means nothing executed. A fallback would be the device
    /// inventing timing again, one layer down.
    #[test]
    fn an_assignment_without_a_usable_duration_executes_nothing() {
        for assignment in ["{}", "read", r#"{"duration_min":0}"#, r#"{"duration_min":"soon"}"#] {
            assert_eq!(real_delay(assignment, 1.0), None, "{assignment} must not sleep");
        }
    }
}
