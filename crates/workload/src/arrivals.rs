//! Arrival-curve family for the area-preserving demand model.
//!
//! Every curve here reshapes WHEN the N experiments arrive over the window
//! [0, T]; none changes HOW MANY (the area invariant). `envelope` is the
//! diurnal density shape; the sampler (added later) draws N times under it.

use crate::distributions::sample_gamma_gap;
use rand::Rng;
use std::f64::consts::PI;

const HOURS_PER_DAY: f64 = 24.0;
const MINUTES_PER_HOUR: f64 = 60.0;
/// Resolution of the numeric envelope-CDF used to warp arrival placement.
const CDF_GRID: usize = 2048;

/// Relative arrival density at simulated-minute `t`, magnitude-free.
///
/// - `cyclicality` in [0,1]: 0 = flat (constant 1.0), 1 = full daily swing.
/// - `peak_hour` in [0,24): hour of day where density peaks.
///
/// Returns a non-negative multiplier averaging 1.0 over a full day, so it
/// redistributes arrivals without changing their count.
pub fn envelope(t: f64, cyclicality: f64, peak_hour: f64) -> f64 {
    let c = cyclicality.clamp(0.0, 1.0);
    let hour = (t / MINUTES_PER_HOUR).rem_euclid(HOURS_PER_DAY);
    let phase = 2.0 * PI * (hour - peak_hour) / HOURS_PER_DAY;
    (1.0 + c * phase.cos()).max(0.0)
}

/// Map burstiness in [0,1] to a Gamma shape (CV = 1/sqrt(shape)):
/// 0 -> steady/regular, 0.5 -> exponential (Poisson), 1 -> tight clumps.
pub fn burstiness_to_shape(b: f64) -> f64 {
    let b = b.clamp(0.001, 0.999);
    (1.0 - b) / b
}

/// Place exactly `n` arrival times in [0, T], area-preserving. Burstiness sets
/// clumpiness of the raw spacing; the envelope (cyclicality, peak_hour) warps
/// placement toward busy hours. Always returns `n` sorted times — N conserved.
pub fn sample_times(n: usize, duration: f64, p: &CurveParams, rng: &mut impl Rng) -> Vec<f64> {
    if n == 0 || duration <= 0.0 {
        return Vec::new();
    }
    let fractions = cumulative_fractions(n, p.burstiness, rng);
    let cdf = envelope_cdf(duration, p.cyclicality, p.peak_hour);
    fractions.iter().map(|&f| invert_cdf(&cdf, f, duration)).collect()
}

/// Curve-shape parameters (all area-preserving).
pub struct CurveParams {
    pub burstiness: f64,
    pub cyclicality: f64,
    pub peak_hour: f64,
}

/// `n` cumulative arrival fractions in (0,1], from normalized Gamma gaps.
fn cumulative_fractions(n: usize, burstiness: f64, rng: &mut impl Rng) -> Vec<f64> {
    let shape = burstiness_to_shape(burstiness);
    let gaps: Vec<f64> = (0..n).map(|_| sample_gamma_gap(shape, 1.0, rng)).collect();
    let total: f64 = gaps.iter().sum();
    let mut acc = 0.0;
    gaps.iter().map(|g| { acc += g; acc / total }).collect()
}

/// Cumulative distribution of the arrival envelope over [0, T], normalized to
/// end at 1.0. `cdf[i]` is the fraction of arrivals expected by time i·T/GRID.
fn envelope_cdf(duration: f64, cyclicality: f64, peak_hour: f64) -> Vec<f64> {
    let step = duration / CDF_GRID as f64;
    let mut cdf = Vec::with_capacity(CDF_GRID + 1);
    let mut acc = 0.0;
    cdf.push(0.0);
    for i in 0..CDF_GRID {
        acc += envelope((i as f64 + 0.5) * step, cyclicality, peak_hour);
        cdf.push(acc);
    }
    let total = *cdf.last().unwrap();
    cdf.iter().map(|c| c / total).collect()
}

/// Invert the numeric CDF: find time whose cumulative fraction == `target`, interpolating
/// linearly inside the grid cell that holds it. `cdf` has `len - 1` cells, so a point's time
/// is `(cell + frac) / (len - 1) · T`. Rebuild slice 2 (audit P11): this returned the cell
/// index over `len`, which snapped every arrival onto a 10080/2049-min grid and stacked
/// 437 of the default 900 onto shared instants. Result lies in [0, T): an arrival exactly
/// at T would fall outside the window, so the top is clamped one ulp below it.
fn invert_cdf(cdf: &[f64], target: f64, duration: f64) -> f64 {
    let hi = cdf.partition_point(|&c| c < target).clamp(1, cdf.len() - 1);
    let (a, b) = (cdf[hi - 1], cdf[hi]);
    let frac = if b > a { ((target - a) / (b - a)).clamp(0.0, 1.0) } else { 0.0 };
    let t = ((hi - 1) as f64 + frac) / (cdf.len() - 1) as f64 * duration;
    t.min(below(duration))
}

/// The largest f64 strictly below a positive `x` (`f64::next_down`, stable only from 1.86).
fn below(x: f64) -> f64 {
    f64::from_bits(x.to_bits() - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    use rand::SeedableRng;

    fn params(burstiness: f64, cyclicality: f64) -> CurveParams {
        CurveParams { burstiness, cyclicality, peak_hour: 8.0 }
    }

    #[test]
    fn burstiness_shape_spectrum() {
        // Clumping-only mapping: b=0.5 is Poisson (shape 1); lower is steadier
        // (higher shape), higher is burstier (lower shape). No frequency term.
        assert!((burstiness_to_shape(0.5) - 1.0).abs() < 1e-9);
        assert!(burstiness_to_shape(0.1) > burstiness_to_shape(0.5));
        assert!(burstiness_to_shape(0.9) < burstiness_to_shape(0.5));
    }

    fn gap_cv(burstiness: f64, rng: &mut rand::rngs::StdRng) -> f64 {
        let ts = sample_times(2000, 10080.0, &params(burstiness, 0.0), rng);
        let gaps: Vec<f64> = ts.windows(2).map(|w| w[1] - w[0]).collect();
        let m = gaps.iter().sum::<f64>() / gaps.len() as f64;
        let var = gaps.iter().map(|g| (g - m).powi(2)).sum::<f64>() / gaps.len() as f64;
        var.sqrt() / m
    }

    #[test]
    fn bursty_gaps_vary_more_than_steady() {
        let mut rng = rand::rngs::StdRng::seed_from_u64(11);
        let steady = gap_cv(0.05, &mut rng);
        let bursty = gap_cv(0.95, &mut rng);
        assert!(bursty > steady, "bursty CV {bursty} should exceed steady CV {steady}");
    }

    /// THE core invariant: exactly N sorted times inside [0, T] for every burstiness x
    /// cyclicality x peak_hour x seed — curve params reshape WHEN, never HOW MANY — and
    /// nothing at all for N = 0 or T = 0.
    #[test]
    fn area_invariant_count_equals_n() {
        for seed in [1_u64, 42, 2026] {
            let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
            for &b in &[0.0, 0.25, 0.5, 0.75, 1.0] {
                for &c in &[0.0, 0.5, 1.0] {
                    for &peak_hour in &[0.0, 8.0, 18.0] {
                        let ts = sample_times(600, 2880.0, &CurveParams { burstiness: b, cyclicality: c, peak_hour }, &mut rng);
                        assert_eq!(ts.len(), 600, "b={b} c={c} pk={peak_hour} seed={seed}");
                        assert!(ts.iter().all(|&t| (0.0..=2880.0).contains(&t)) && ts.windows(2).all(|w| w[0] <= w[1]));
                    }
                }
            }
        }
        let mut rng = rand::rngs::StdRng::seed_from_u64(3);
        assert!(sample_times(0, 1000.0, &params(0.5, 0.5), &mut rng).is_empty());
        assert!(sample_times(100, 0.0, &params(0.5, 0.5), &mut rng).is_empty());
    }

    /// On a flat envelope the CDF is the identity, so the inverse is `target · T` exactly
    /// (no grid), and the top fraction 1.0 stays strictly inside the window.
    #[test]
    fn the_inverse_interpolates_inside_a_cell_and_stays_below_t() {
        let cdf = envelope_cdf(10080.0, 0.0, 8.0);
        for &f in &[0.0, 1e-6, 0.123_456_7, 0.5, 0.999_999] {
            let t = invert_cdf(&cdf, f, 10080.0);
            assert!((t - f * 10080.0).abs() < 1e-6, "f={f}: {t} vs {}", f * 10080.0);
        }
        let top = invert_cdf(&cdf, 1.0, 10080.0);
        assert!(top < 10080.0 && top > 10080.0 - 1e-9, "top {top}");
    }

    #[test]
    fn cyclicality_concentrates_near_peak() {
        // With full cycle, more arrivals land in the 8h peak window than at c=0.
        let mut rng = rand::rngs::StdRng::seed_from_u64(1);
        let mut peak_frac = |c| {
            let ts = sample_times(4000, 1440.0, &params(0.5, c), &mut rng);
            let (lo, hi) = (4.0 * MINUTES_PER_HOUR, 12.0 * MINUTES_PER_HOUR);
            ts.iter().filter(|&&t| (lo..hi).contains(&t)).count()
        };
        let (full, flat) = (peak_frac(1.0), peak_frac(0.0));
        assert!(full > flat, "full-cycle {full} should exceed flat {flat}");
    }

    /// The envelope is flat at c = 0, peaks at 2 (1 + cos 0) at the peak hour, never goes
    /// negative, and averages exactly 1 over a day for any c and peak (area-preserving).
    #[test]
    fn the_envelope_peaks_at_its_hour_and_averages_one_over_a_day() {
        let peak = 8.0 * MINUTES_PER_HOUR;
        assert!([0.0, 123.0, 5000.0, 10080.0].iter().all(|&t| (envelope(t, 0.0, 8.0) - 1.0).abs() < 1e-12));
        assert!((envelope(peak, 1.0, 8.0) - 2.0).abs() < 1e-9);
        assert!(envelope(peak, 1.0, 8.0) > envelope(peak + 6.0 * MINUTES_PER_HOUR, 1.0, 8.0));
        assert!((0..24).all(|h| envelope(h as f64 * MINUTES_PER_HOUR, 1.0, 8.0) >= 0.0));
        for &c in &[0.0, 0.3, 0.7, 1.0] {
            for &pk in &[0.0, 6.0, 8.0, 18.0] {
                let n = 10_000;
                let mean = (0..n).map(|i| envelope(i as f64 * HOURS_PER_DAY * MINUTES_PER_HOUR / n as f64, c, pk)).sum::<f64>() / n as f64;
                assert!((mean - 1.0).abs() < 1e-3, "c={c} peak={pk} mean={mean}");
            }
        }
    }
}
