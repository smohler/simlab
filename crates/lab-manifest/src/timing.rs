//! How long an instrument takes: a number of minutes, or a distribution to draw from.
//!
//! ```toml
//! processing_time = 12                                              # always 12 minutes
//! processing_time = { distribution = "normal", mean = 12.0, std_dev = 1.5 }
//! processing_time = { distribution = "uniform", min = 10.0, max = 14.0 }
//! ```
//!
//! Deserialized by hand rather than as an untagged enum: an untagged enum answers every
//! mistake with "data did not match any variant", where this says which field is wrong.

use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Timing {
    /// Always exactly this many minutes.
    Fixed(f64),
    Distribution(Distribution),
}

/// The table form, tagged by `distribution`. Parameters are each family's native ones,
/// except `exponential`, which takes its `mean` — the number a person knows — rather
/// than a rate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "distribution", rename_all = "lowercase", deny_unknown_fields)]
pub enum Distribution {
    Normal { mean: f64, std_dev: f64 },
    Uniform { min: f64, max: f64 },
    /// Of the underlying normal: the median is `exp(mu)`.
    LogNormal { mu: f64, sigma: f64 },
    Exponential { mean: f64 },
    Gamma { shape: f64, scale: f64 },
    /// Beta(alpha, beta) stretched onto `[min, max]`.
    Beta { alpha: f64, beta: f64, min: f64, max: f64 },
}

impl Timing {
    /// The expected value, in minutes.
    pub fn mean(&self) -> f64 {
        match self {
            Timing::Fixed(v) => *v,
            Timing::Distribution(d) => d.mean(),
        }
    }

    /// `Err` names the offending parameter.
    pub fn check(&self) -> Result<(), String> {
        match self {
            Timing::Fixed(v) => positive("a fixed time", *v),
            Timing::Distribution(d) => d.check(),
        }
    }
}

impl Distribution {
    pub fn mean(&self) -> f64 {
        match *self {
            Distribution::Normal { mean, .. } | Distribution::Exponential { mean } => mean,
            Distribution::Uniform { min, max } => (min + max) / 2.0,
            Distribution::LogNormal { mu, sigma } => (mu + sigma * sigma / 2.0).exp(),
            Distribution::Gamma { shape, scale } => shape * scale,
            Distribution::Beta { alpha, beta, min, max } => min + (max - min) * alpha / (alpha + beta),
        }
    }

    fn check(&self) -> Result<(), String> {
        match *self {
            Distribution::Normal { mean, std_dev } => positive("mean", mean).and(at_least_zero("std_dev", std_dev)),
            Distribution::Uniform { min, max } => at_least_zero("min", min).and(ordered(min, max)),
            Distribution::LogNormal { mu, sigma } => finite("mu", mu).and(at_least_zero("sigma", sigma)),
            Distribution::Exponential { mean } => positive("mean", mean),
            Distribution::Gamma { shape, scale } => positive("shape", shape).and(positive("scale", scale)),
            Distribution::Beta { alpha, beta, min, max } => positive("alpha", alpha)
                .and(positive("beta", beta))
                .and(at_least_zero("min", min))
                .and(ordered(min, max)),
        }
    }
}

fn finite(name: &str, v: f64) -> Result<(), String> {
    if v.is_finite() { Ok(()) } else { Err(format!("{name} must be a finite number, got {v}")) }
}

fn positive(name: &str, v: f64) -> Result<(), String> {
    finite(name, v)?;
    if v > 0.0 { Ok(()) } else { Err(format!("{name} must be greater than 0, got {v}")) }
}

fn at_least_zero(name: &str, v: f64) -> Result<(), String> {
    finite(name, v)?;
    if v >= 0.0 { Ok(()) } else { Err(format!("{name} must not be negative, got {v}")) }
}

fn ordered(min: f64, max: f64) -> Result<(), String> {
    positive("max", max)?;
    if min < max { Ok(()) } else { Err(format!("min ({min}) must be less than max ({max})")) }
}

impl Serialize for Timing {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Timing::Fixed(v) => s.serialize_f64(*v),
            Timing::Distribution(d) => d.serialize(s),
        }
    }
}

impl<'de> Deserialize<'de> for Timing {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(TimingVisitor)
    }
}

struct TimingVisitor;

impl<'de> Visitor<'de> for TimingVisitor {
    type Value = Timing;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("minutes as a number, or a table like { distribution = \"normal\", mean = 12.0, std_dev = 1.5 }")
    }

    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Timing, E> {
        Ok(Timing::Fixed(v))
    }

    // TOML writes `12` as an integer; minutes are minutes either way.
    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Timing, E> {
        Ok(Timing::Fixed(v as f64))
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Timing, E> {
        Ok(Timing::Fixed(v as f64))
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Timing, A::Error> {
        Distribution::deserialize(de::value::MapAccessDeserializer::new(map)).map(Timing::Distribution)
    }
}
