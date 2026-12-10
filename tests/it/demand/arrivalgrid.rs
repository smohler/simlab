//! Rebuild slice 2 (audit P11): generated arrivals are continuous, not snapped to a grid.
//!
//! `arrivals::invert_cdf` returned `idx / cdf.len() * T` with `cdf.len() = 2049`, so every
//! generated arrival sat on a 10080/2049 ≈ 4.92-min grid (the divisor was also off by one:
//! the CDF has 2048 cells, not 2049). At the default 900 arrivals over a week, 437 of them
//! shared an instant with another at seed 42, which is the only reason the admission queue
//! ever held more than one experiment and why every queue rule's default looked alike.
//! The fix interpolates within the CDF cell and divides by the cell count; N is decided
//! before placement, so it stays exact (`arrivals.rs`'s area-invariance test).
//!
//! Failed on the code before the change: run against the old `invert_cdf`, all 900 arrivals
//! at each seed lie on the grid and 437 (seed 42) share an instant (checked at slice 2).

use simlab::demand;
use simlab::parameters::Parameters;

/// The old grid's spacing: the week split into `cdf.len()` = 2049 steps.
const OLD_STEP: f64 = 10080.0 / 2049.0;
/// The old code's largest index (`.min(cdf.len() - 1)`), so its grid ended at 2048 steps.
const OLD_TOP: f64 = 2048.0;

/// Is `t` a point the old code could return, `k · OLD_STEP` for `k` in `0..=2048`, to within
/// floating-point noise? `k = 2049` is T itself, which the old code never produced. The
/// window's LAST arrival sits there (one ulp below T) by construction, independent of the
/// grid: `cumulative_fractions` normalises N gaps by their sum, so its last fraction is 1.0.
fn on_old_grid(t: f64) -> bool {
    let k = t / OLD_STEP;
    (k - k.round()).abs() < 1e-9 && k.round() <= OLD_TOP
}

/// How many arrivals share their exact instant with at least one other.
fn sharing_an_instant(times: &[f64]) -> usize {
    let mut sorted = times.to_vec();
    sorted.sort_by(f64::total_cmp);
    (0..sorted.len())
        .filter(|&i| (i > 0 && sorted[i - 1] == sorted[i]) || sorted.get(i + 1) == Some(&sorted[i]))
        .count()
}

fn default_arrivals(seed: u64) -> Vec<f64> {
    demand::generate(&Parameters::default(), seed).iter().map(|e| e.time).collect()
}

#[test]
fn no_default_arrival_lies_on_the_old_grid() {
    for seed in [42_u64, 17, 71] {
        let times = default_arrivals(seed);
        let on_grid = times.iter().filter(|&&t| on_old_grid(t)).count();
        assert_eq!(on_grid, 0, "seed {seed}: {on_grid} of {} arrivals on the 10080/2049 grid", times.len());
    }
}

#[test]
fn fewer_than_one_percent_of_default_arrivals_share_an_instant() {
    for seed in [42_u64, 17, 71] {
        let times = default_arrivals(seed);
        let shared = sharing_an_instant(&times);
        assert!(shared * 100 < times.len(), "seed {seed}: {shared} of {} arrivals share an instant", times.len());
    }
}

#[test]
fn default_arrivals_stay_inside_the_window_and_number_exactly_n() {
    let p = Parameters::default();
    for seed in [42_u64, 17, 71] {
        let times = default_arrivals(seed);
        assert_eq!(times.len(), p.total_experiments, "seed {seed}");
        assert!(times.iter().all(|&t| (0.0..p.duration()).contains(&t)), "seed {seed}: an arrival outside [0, T)");
    }
}
