//! Tests for [`super::failure`]. The rate arithmetic and the seeded stream — moved here
//! with the code they cover (S-58), when `task_runner.rs` crossed the file-length limit.

#[cfg(test)]
mod tests {
    use super::super::failure::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    /// The three injected-failure rates must each be a probability and, since the loader
    /// splits one clamped `FAIL_RATE` across them, they must also sum to at most 1.0.
    fn assert_valid_rates(config: &FailureConfig) {
        for rate in [
            config.failure_rate,
            config.disconnect_rate,
            config.timeout_rate,
        ] {
            assert!((0.0..=1.0).contains(&rate), "rate out of range: {rate}");
        }
        let total = config.failure_rate + config.disconnect_rate + config.timeout_rate;
        assert!(total <= 1.0, "rates sum above 1.0: {total}");
    }

    /// Holds the env lock as a READER (S-159): the subject is the loader, and `FAIL_RATE` is
    /// written by `the_seed_decides_the_failure_stream` below. A reader that skips the lock is
    /// the exact shape of the failure that ticket measured.
    #[test]
    fn the_rates_a_container_starts_with_are_probabilities() {
        let _env = super::super::envlock::acquire();
        assert_valid_rates(Injector::seeded(None).rates());
    }

    /// S-60's check line: the headline `FAIL_RATE` is the fraction of tasks that fail, all
    /// three kinds together. No env, so nothing races: `split` takes the rate as a parameter.
    #[test]
    fn the_headline_rate_is_the_total_failure_fraction() {
        let asked = 0.2;
        let config = split(asked);
        let sum = config.failure_rate + config.disconnect_rate + config.timeout_rate;
        assert!((sum - asked).abs() < 1e-6, "the split does not sum to the rate: {sum}");

        let injector = Injector::new(config, StdRng::seed_from_u64(7));
        let draws = 20_000;
        let failed = (0..draws).filter(|_| injector.check().is_some()).count();
        // 20 000 draws at 0.2 have a standard error of 0.0028, so 0.01 is ~3.5 of them and
        // the seed is fixed anyway. A 1.18% observed rate — the old task_failure-only share —
        // is 60 standard errors out.
        let observed = f64::from(failed as u32) / f64::from(draws);
        assert!((observed - 0.2).abs() < 0.01, "asked 0.2, observed {observed}");
    }

    /// A device brought up without `FAIL_RATE` never fails: injecting anything there would
    /// put failures into a run the host did not ask for any.
    #[test]
    fn a_default_injector_never_fails() {
        let injector = Injector::new(FailureConfig::default(), StdRng::seed_from_u64(1));
        for _ in 0..200 {
            assert_eq!(injector.check(), None, "a perfect lab failed");
        }
    }

    /// The whole point of a rate of 1.0: every task fails, and the message is one of the
    /// five the device can report — not an empty string a caller would treat as success.
    #[test]
    fn a_certain_failure_always_names_itself() {
        let certain = FailureConfig { failure_rate: 1.0, ..FailureConfig::default() };
        let injector = Injector::new(certain, StdRng::seed_from_u64(1));
        for _ in 0..50 {
            let why = injector.check().expect("a rate of 1.0 must fail");
            assert!(!why.is_empty(), "a failure with no reason cannot be reported");
        }
    }

    /// S-56 through the real loader: the same seed replays the same failures, a different
    /// one does not. The seed is an argument now (one pooled process runs several devices),
    /// so only `FAIL_RATE` comes from the env. It was `thread_rng()` per roll, so a `cloud` run's failures landed
    /// somewhere else on every repeat and no distributed resilience finding could be checked
    /// twice. A rate is needed at all, or every draw is `None` and any seed passes.
    ///
    /// The sole WRITER of `FAIL_RATE`, which is not the same as having nothing to race
    /// with — that is what this comment used to claim, and S-159 measured the readers it
    /// forgot: `Injector::seeded` above and `TaskRunner::new` in `task_runner_test`, one of
    /// which failed at `0.5 * 10/17`. The lock is held across the whole body, including the
    /// `remove_var`s, so no sibling can observe the window where the rate is set.
    #[test]
    fn the_seed_decides_the_failure_stream() {
        let _env = super::super::envlock::acquire();
        let injected = |seed: u64| {
            let injector = Injector::seeded(Some(seed));
            (0..40).map(|_| injector.check()).collect::<Vec<_>>()
        };
        unsafe { std::env::set_var("FAIL_RATE", "0.5") };
        assert_eq!(injected(99), injected(99), "the same seed must replay");
        let same = injected(99);
        let other = injected(100);
        unsafe { std::env::remove_var("FAIL_RATE") };
        assert_ne!(same, other, "two seeds share a device stream");
    }
}
