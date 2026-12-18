//! The two factors ldr discounts a delay by, and what they are measured from: the REACH of a
//! delay to its experiment's result (the expected share of it that raises the bound on the
//! experiment's completion, under a normal margin) and the RATE at which entries that would
//! overtake it arrive (its PERSISTENCE is `exp(-rate x time until it starts)`). And the TAIL of
//! a step, the longest chain of planned minutes that can only follow it.

use crate::paths::plan::Plan;

/// The standard normal density.
pub fn density(z: f64) -> f64 {
    (-0.5 * z * z).exp() / (2.0 * std::f64::consts::PI).sqrt()
}

/// The standard normal distribution function (the complementary error function by its Chebyshev
/// fit, Numerical Recipes `erfcc`, relative error below 1.2e-7).
pub fn normal(z: f64) -> f64 {
    let x = z.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.5 * x);
    let c = [-1.265_512_23, 1.000_023_68, 0.374_091_96, 0.096_784_18, -0.186_288_06, 0.278_868_07, -1.135_203_98, 1.488_515_87, -0.822_152_23, 0.170_872_77];
    let poly = c.iter().rev().fold(0.0, |acc, &k| acc * t + k);
    let erfc = t * (-x * x + poly).exp();
    if z >= 0.0 { 1.0 - 0.5 * erfc } else { 0.5 * erfc }
}

/// `E[(a - M)+] / sigma` for `M` standard normal at `z = (a - mu) / sigma`: `z Phi(z) + phi(z)`.
fn psi(z: f64) -> f64 {
    z * normal(z) + density(z)
}

/// The share of a delay `d > 0` that reaches the experiment's result. The experiment completes no
/// earlier than the larger of two bounds, the delayed entry's and the rest's, and the rest's lies a
/// margin `M` beyond the entry's: the delay raises the larger by `min(d, max(0, d - M))`. With
/// `M` normal of mean `mu` and deviation `sigma` the expected rise is
/// `sigma (psi((d - mu) / sigma) - psi(-mu / sigma))`; over `d`, the reach. With no spread it is the
/// rise at `M = mu`.
pub fn reach(d: f64, mu: f64, sigma: f64) -> f64 {
    let share = if sigma > 1e-9 { sigma / d * (psi((d - mu) / sigma) - psi(-mu / sigma)) } else { (d - mu) / d };
    share.clamp(0.0, 1.0)
}

/// Entries that joined a pool's queues lately, by key at today's prices: how often one that
/// outranks a given key arrives, per minute per instrument.
#[derive(Debug, Clone)]
pub struct Rates {
    keys: Vec<f64>,
    per: f64,
}

impl Rates {
    /// `keys` joined between `since` and `now`, over `servers` instruments.
    pub fn new(mut keys: Vec<f64>, since: f64, now: f64, servers: usize) -> Self {
        keys.sort_by(f64::total_cmp);
        Self { keys, per: 1.0 / ((now - since).max(1.0) * servers.max(1) as f64) }
    }

    /// Arrivals of key below `key`, per minute per instrument.
    pub fn rate(&self, key: f64) -> f64 {
        self.keys.partition_point(|&k| k < key) as f64 * self.per
    }
}

/// Each step's tail: the largest total of planned minutes along a chain of steps that depend on
/// it (directly or not), 0 for a last step.
pub fn tails(plan: &Plan) -> Vec<f64> {
    let mut tail = vec![0.0; plan.steps.len()];
    for j in (0..plan.steps.len()).rev() {
        for &d in plan.steps[j].deps.iter().filter(|&&d| usize::from(d) < j) {
            tail[usize::from(d)] = f64::max(tail[usize::from(d)], plan.steps[j].minutes + tail[j]);
        }
    }
    tail
}
