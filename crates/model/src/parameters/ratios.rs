//! `Parameters::node_type_ratios` on the wire: the random layout's share of each instrument class,
//! in the order [Storage, Single/Long, Multi/Short, Multi/Long, Trash, Single/Short].
//!
//! Single/Short became a processing class when storage got its own capacity, and its share came
//! sixth so every earlier position keeps its meaning. A file of five shares is read with the sixth
//! at 0, and shares whose sixth is 0 are written as five, so a parameters file that gives
//! Single/Short no share reads, lays out and writes exactly as before.

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The classes `node_type_ratios` shares out, by name, in its order.
pub const NODE_RATIO_NAMES: [&str; 6] = ["Storage", "Single/Long", "Multi/Short", "Multi/Long", "Trash", "Single/Short"];

/// The Single/Short share's position: last, so a five-share file keeps its meaning.
pub const SINGLE_SHORT_SHARE: usize = 5;

pub fn serialize<S: Serializer>(ratios: &[f64; 6], s: S) -> Result<S::Ok, S::Error> {
    let len = if ratios[SINGLE_SHORT_SHARE] == 0.0 { 5 } else { 6 };
    ratios[..len].serialize(s)
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[f64; 6], D::Error> {
    let v = Vec::<f64>::deserialize(d)?;
    match v[..] {
        [a, b, c, e, t] => Ok([a, b, c, e, t, 0.0]),
        [a, b, c, e, t, s] => Ok([a, b, c, e, t, s]),
        _ => Err(D::Error::custom(format!(
            "node_type_ratios has {} shares; give 5 (Storage, Single/Long, Multi/Short, Multi/Long, Trash) or 6 (and Single/Short)",
            v.len()
        ))),
    }
}
