const BIN_COUNT: usize = 20;

/// A binned histogram over a `[lo, hi]` efficiency window.
pub struct Histogram {
    pub bins: Vec<usize>,
    pub lo: f64,
    pub hi: f64,
    pub bin_width: f64,
    pub max_count: usize,
}

/// Build a histogram over the full [0, 100] range. Test-only convenience;
/// production paths use `build_ranged` with a data-driven window.
#[cfg(test)]
pub fn build(values: &[f64]) -> Histogram {
    build_ranged(values, 0.0, 100.0)
}

/// Build a histogram over an explicit `[lo, hi]` window, so multiple series can
/// share identical bins and be compared. Zooming to the data range is what makes
/// tightly-clustered outcomes (e.g. all near 85%) visually separable.
pub fn build_ranged(values: &[f64], lo: f64, hi: f64) -> Histogram {
    let span = (hi - lo).max(1e-9);
    let bin_width = span / BIN_COUNT as f64;
    let mut bins = vec![0usize; BIN_COUNT];
    for &v in values {
        bins[bin_index(v, lo, bin_width)] += 1;
    }
    let max_count = bins.iter().copied().max().unwrap_or(0);
    Histogram { bins, lo, hi, bin_width, max_count }
}

/// A padded [lo, hi] window covering `values`, so bars don't touch the edges.
/// Falls back to [0, 100] when values are absent or degenerate.
pub fn range_for(values: &[f64]) -> (f64, f64) {
    let lo = values.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !lo.is_finite() || !hi.is_finite() {
        return (0.0, 100.0);
    }
    let pad = ((hi - lo) * 0.1).max(1.0);
    ((lo - pad).max(0.0), (hi + pad).min(100.0))
}

fn bin_index(v: f64, lo: f64, bin_width: f64) -> usize {
    let idx = ((v - lo) / bin_width).floor().max(0.0) as usize;
    idx.min(BIN_COUNT - 1)
}

/// Mean of the sampled values (the Monte-Carlo expectation estimate).
pub fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().sum::<f64>() / values.len() as f64
}

/// Sample standard deviation of the values (spread of the outcome distribution).
pub fn std(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let m = mean(values);
    let var = values.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (values.len() - 1) as f64;
    var.sqrt()
}

/// Coefficient of variation (std/mean) as a percent; 0 when the mean is ~0.
pub fn cv(values: &[f64]) -> f64 {
    let m = mean(values);
    if m.abs() < 1e-9 {
        return 0.0;
    }
    100.0 * std(values) / m
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every value lands in a bin, 100% in the last rather than past it, and a ranged
    /// histogram zooms to its window.
    #[test]
    fn every_value_lands_in_a_bin() {
        assert_eq!(build(&[10.0, 25.0, 90.0, 99.9]).bins.iter().sum::<usize>(), 4);
        assert_eq!(build(&[100.0]).bins[BIN_COUNT - 1], 1);
        let h = build_ranged(&[80.0, 85.0, 90.0], 80.0, 90.0);
        assert_eq!((h.lo, h.hi, h.bins.iter().sum::<usize>()), (80.0, 90.0, 3));
    }

    #[test]
    fn range_for_pads_and_clamps_and_an_empty_input_is_the_full_range() {
        let (lo, hi) = range_for(&[84.0, 90.0]);
        assert!((0.0..84.0).contains(&lo) && hi > 90.0 && hi <= 100.0);
        assert_eq!(range_for(&[]), (0.0, 100.0));
    }

    /// Sample statistics (n-1 denominator); an empty or zero-mean input is 0, not NaN.
    #[test]
    fn mean_std_and_cv_are_sample_statistics() {
        assert_eq!((mean(&[10.0, 20.0, 30.0]), mean(&[])), (20.0, 0.0));
        assert_eq!(std(&[5.0, 5.0, 5.0]), 0.0);
        assert!((std(&[2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]) - 2.1381).abs() < 1e-3);
        assert!((cv(&[8.0, 12.0]) - 28.284).abs() < 1e-2);
        assert_eq!(cv(&[0.0, 0.0]), 0.0);
    }
}
