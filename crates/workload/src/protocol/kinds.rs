//! A step's `kind` both ways: the file's friendly name to `NodeTraits` ([`kind_from_name`])
//! and back ([`kind_name`]), plus the class as the page and Help state it ([`class_label`]).
//! Moved out of `protocol.rs` (unchanged) when export needed the inverse beside it, so the
//! two directions of one table live in one place.

use crate::graph::{MEASUREMENT_TRAITS, NodeCapacity, NodeDuration, NodeTraits, STORAGE_TRAITS, TRASH_TRAITS};

/// Accepted `kind` names, in the order the error message lists them. The class labels a lab
/// manifest uses (`Multi/Short`, ...) are accepted as well, case aside (issue #34), so a file's
/// author need not translate a manifest's `multi` x `short` into `liquid`.
pub(super) const KINDS: [&str; 7] = ["storage", "liquid", "liquidfast", "liquidslow", "incubate", "measure", "trash"];

/// The class labels, as the manifest's capacity x duration reads them. Single/Short is the
/// storage class: every experiment starts and ends there, so it is never a processing step's.
pub(super) const CLASSES: [&str; 5] = ["Single/Short", "Single/Long", "Multi/Short", "Multi/Long", "Trash"];

/// Friendly name to `NodeTraits`; `liquidfast` aliases `liquid` (Multi/Short).
///
/// `pub` since S-167: a deployed device registers one of these names as its `DEVICE_TYPE`, and
/// `fidelity::census` compares that against a node's traits through this same table rather
/// than a second one — a private copy is how the two vocabularies would come to disagree.
pub fn kind_from_name(name: &str) -> Result<NodeTraits, String> {
    use NodeCapacity::{MultiSample, SingleSample};
    use NodeDuration::{LongDuration, ShortDuration};
    match class_kind(name).unwrap_or(name) {
        "storage" => Ok(STORAGE_TRAITS),
        "liquid" | "liquidfast" => Ok(NodeTraits::new(MultiSample, ShortDuration)),
        "liquidslow" => Ok(NodeTraits::new(MultiSample, LongDuration)),
        "incubate" => Ok(NodeTraits::new(SingleSample, LongDuration)),
        "measure" => Ok(MEASUREMENT_TRAITS),
        "trash" => Ok(TRASH_TRAITS),
        _ => Err(format!("unknown kind '{name}'; valid kinds: {}, or a class: {}", KINDS.join(", "), CLASSES.join(", "))),
    }
}

/// A class label (`multi/short`, any case, spaces around the slash allowed) as the kind it is.
fn class_kind(name: &str) -> Option<&'static str> {
    let wanted: String = name.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    let kinds = ["storage", "incubate", "liquid", "liquidslow", "trash"];
    CLASSES.iter().zip(kinds).find(|(c, _)| c.to_lowercase() == wanted).map(|(_, k)| k)
}

/// The file's name for a class: the inverse of [`kind_from_name`]. Single/Long is written
/// `incubate`, one of its two names there (`measure` is the other, the same pool).
pub fn kind_name(t: NodeTraits) -> &'static str {
    use NodeCapacity::{MultiSample, SingleSample, Trash};
    use NodeDuration::{LongDuration, ShortDuration};
    match (t.capacity, t.duration) {
        (SingleSample, ShortDuration) => "storage",
        (SingleSample, LongDuration) => "incubate",
        (MultiSample, ShortDuration) => "liquid",
        (MultiSample, LongDuration) => "liquidslow",
        (Trash, _) => "trash",
    }
}

/// The class as capacity x duration, the way the page and Help write it — never as a kind.
pub fn class_label(t: NodeTraits) -> &'static str {
    use NodeCapacity::{MultiSample, SingleSample, Trash};
    use NodeDuration::{LongDuration, ShortDuration};
    match (t.capacity, t.duration) {
        (SingleSample, ShortDuration) => "Single/Short",
        (SingleSample, LongDuration) => "Single/Long",
        (MultiSample, ShortDuration) => "Multi/Short",
        (MultiSample, LongDuration) => "Multi/Long",
        (Trash, _) => "Trash",
    }
}
