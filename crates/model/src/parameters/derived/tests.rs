//! The transit/processing split: `T = b2b + i2i`, `P = 5 node means (storage and the four processing classes) + downtime`, and the
//! `transit_fraction` setter that moves the split while holding the time budget.

use crate::distributions::TimingDistribution as TD;
use crate::parameters::Parameters;

/// Every timing knob set to a known value, so each sum is checkable by hand.
fn timed(b2b: f64, i2i: f64, node: f64, downtime: f64) -> Parameters {
    Parameters {
        b2b_time: b2b,
        i2i_time: i2i,
        storage_time: TD::constant(node),
        single_short_time: TD::constant(node),
        single_long_time: TD::constant(node),
        multi_short_time: TD::constant(node),
        multi_long_time: TD::constant(node),
        downtime,
        ..Parameters::default()
    }
}

/// Downtime is inside P, and the sums read `mean()`, not a draw — Uniform(4,6) weighs
/// the same as a constant 5.
#[test]
fn the_totals_sum_hops_and_node_means_plus_downtime() {
    assert_eq!(timed(3.0, 1.0, 0.0, 0.0).transit_time_total(), 4.0);
    assert_eq!(timed(0.0, 0.0, 10.0, 60.0).processing_time_total(), 110.0, "5 x 10 + 60");
    let mut p = timed(0.0, 0.0, 5.0, 0.0);
    let constant = p.processing_time_total();
    p.single_short_time = TD::Full {
        dist_type: crate::distributions::DistributionType::Uniform,
        params: crate::distributions::DistributionParams::Uniform { min: 4.0, max: 6.0 },
    };
    assert!((p.processing_time_total() - constant).abs() < 1e-12);
}

/// `T / (T + P)`, in [0, 1], at its endpoints exactly, and 0 rather than NaN untimed.
#[test]
fn transit_fraction_is_t_over_t_plus_p() {
    assert!((timed(3.0, 1.0, 2.0, 8.0).transit_fraction() - 4.0 / 22.0).abs() < 1e-12, "4 / (4 + 18)");
    assert_eq!(timed(5.0, 5.0, 0.0, 0.0).transit_fraction(), 1.0);
    assert_eq!(timed(0.0, 0.0, 10.0, 60.0).transit_fraction(), 0.0);
    assert_eq!(timed(0.0, 0.0, 0.0, 0.0).transit_fraction(), 0.0);
    assert!((0.0..=1.0).contains(&Parameters::default().transit_fraction()));
}

/// The setter round-trips and clamps; the whole point is that the time BUDGET and the
/// within-group mix (b2b:i2i, single_long:single_short) are invariant, only the split moves.
#[test]
fn set_transit_fraction_moves_only_the_split() {
    let base = Parameters::default();
    let budget = base.transit_time_total() + base.processing_time_total();
    for f in [0.0, 0.1, 0.25, 0.5, 0.7, 0.9, 1.0] {
        let mut p = Parameters::default();
        p.set_transit_fraction(f);
        assert!((p.transit_fraction() - f).abs() < 1e-9, "set {f}");
        assert!((p.transit_time_total() + p.processing_time_total() - budget).abs() < 1e-9, "f={f}");
        assert!((p.b2b_time / p.i2i_time - base.b2b_time / base.i2i_time).abs() < 1e-9 || f == 0.0);
        let ratio = p.single_long_time.mean() / p.single_short_time.mean();
        assert!(f == 1.0 || (ratio - base.single_long_time.mean() / base.single_short_time.mean()).abs() < 1e-9);
    }
    let mut p = Parameters::default();
    p.set_transit_fraction(5.0);
    assert_eq!(p.transit_fraction(), 1.0);
    p.set_transit_fraction(-3.0);
    assert_eq!(p.transit_fraction(), 0.0);
}

/// At f=0 transport is instant; at f=1 processing is, downtime included.
#[test]
fn the_endpoints_zero_out_the_opposite_group() {
    let mut p = Parameters::default();
    p.set_transit_fraction(0.0);
    assert_eq!(p.transit_time_total(), 0.0);
    assert!(p.processing_time_total() > 0.0);
    p = Parameters::default();
    p.set_transit_fraction(1.0);
    assert_eq!((p.processing_time_total(), p.downtime), (0.0, 0.0));
}
