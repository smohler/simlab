//! `Parameters::class_mix` on the wire: the weights of the four processing classes, in the order
//! [Single/Long, Multi/Short, Multi/Long, Single/Short].
//!
//! Single/Short became a processing class when storage got its own capacity, and its weight came
//! fourth so every earlier position keeps its meaning. A file of three weights is read with the
//! fourth at 0, and a mix whose fourth weight is 0 is written as three, so a parameters file
//! that never weights Single/Short reads, runs and writes exactly as before.

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The classes `class_mix` weights, by name, in its order.
pub const CLASS_MIX_NAMES: [&str; 4] = ["Single/Long", "Multi/Short", "Multi/Long", "Single/Short"];

pub fn serialize<S: Serializer>(mix: &[f64; 4], s: S) -> Result<S::Ok, S::Error> {
    let len = if mix[3] == 0.0 { 3 } else { 4 };
    mix[..len].serialize(s)
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[f64; 4], D::Error> {
    let v = Vec::<f64>::deserialize(d)?;
    match v[..] {
        [a, b, c] => Ok([a, b, c, 0.0]),
        [a, b, c, e] => Ok([a, b, c, e]),
        _ => Err(D::Error::custom(format!(
            "class_mix has {} weights; give 3 (Single/Long, Multi/Short, Multi/Long) or 4 (and Single/Short)",
            v.len()
        ))),
    }
}
