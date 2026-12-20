//! A step's `kind` both ways: the file's friendly name to `NodeTraits` ([`kind_from_name`])
//! and back ([`kind_name`]), plus the class as the page and Help state it ([`class_label`]).
//! Moved out of `protocol.rs` (unchanged) when export needed the inverse beside it, so the
//! two directions of one table live in one place.

use crate::graph::{MEASUREMENT_TRAITS, NodeCapacity, NodeDuration, NodeTraits, SINGLE_SHORT_TRAITS, STORAGE_TRAITS, TRASH_TRAITS};

/// Accepted `kind` names, in the order the error message lists them. The class labels a lab
/// manifest uses (`Multi/Short`, ...) are accepted as well, case aside (issue #34), so a file's
/// author need not translate a manifest's `multi` x `short` into `liquid`.
pub(super) const KINDS: [&str; 7] = ["storage", "liquid", "liquidfast", "liquidslow", "incubate", "measure", "trash"];

/// The class labels, as the manifest's capacity x duration reads them, and the two roles. Storage
/// is its own capacity, so Single/Short is a processing class (a plate reader), not storage.
pub(super) const CLASSES: [&str; 6] = ["Single/Short", "Single/Long", "Multi/Short", "Multi/Long", "Trash", "Storage"];

/// Friendly name to `NodeTraits`; `liquidfast` aliases `liquid` (Multi/Short).
///
/// `pub` since S-167: a deployed device registers one of these names as its `DEVICE_TYPE`, and
/// `fidelity::census` compares that against a node's traits through this same table rather
/// than a second one — a private copy is how the two vocabularies would come to disagree.
pub fn kind_from_name(name: &str) -> Result<NodeTraits, String> {
    use NodeCapacity::{MultiSample, SingleSample};
    use NodeDuration::{LongDuration, ShortDuration};
    if let Some(class) = class_kind(name) {
        return Ok(class);
    }
    match name {
        "storage" => Ok(STORAGE_TRAITS),
        "liquid" | "liquidfast" => Ok(NodeTraits::new(MultiSample, ShortDuration)),
        "liquidslow" => Ok(NodeTraits::new(MultiSample, LongDuration)),
        "incubate" => Ok(NodeTraits::new(SingleSample, LongDuration)),
        "measure" => Ok(MEASUREMENT_TRAITS),
        "trash" => Ok(TRASH_TRAITS),
        _ => Err(format!("unknown kind '{name}'; valid kinds: {}, or a class: {}", KINDS.join(", "), CLASSES.join(", "))),
    }
}

/// A class label (`multi/short`, any case, spaces around the slash allowed) as the class it is.
fn class_kind(name: &str) -> Option<NodeTraits> {
    let wanted: String = name.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    let classes = [SINGLE_SHORT_TRAITS, MEASUREMENT_TRAITS, NodeTraits::new(NodeCapacity::MultiSample, NodeDuration::ShortDuration), NodeTraits::new(NodeCapacity::MultiSample, NodeDuration::LongDuration), TRASH_TRAITS, STORAGE_TRAITS];
    CLASSES.iter().zip(classes).find(|(c, _)| c.to_lowercase() == wanted).map(|(_, k)| k)
}

/// The file's name for a class: the inverse of [`kind_from_name`]. Single/Long is written
/// `incubate`, one of its two names there (`measure` is the other, the same pool); Single/Short,
/// which has no kind word, by its class label.
pub fn kind_name(t: NodeTraits) -> &'static str {
    use NodeCapacity::{MultiSample, SingleSample, Storage, Trash};
    use NodeDuration::{LongDuration, ShortDuration};
    match (t.capacity, t.duration) {
        (Storage, _) => "storage",
        (SingleSample, ShortDuration) => "Single/Short",
        (SingleSample, LongDuration) => "incubate",
        (MultiSample, ShortDuration) => "liquid",
        (MultiSample, LongDuration) => "liquidslow",
        (Trash, _) => "trash",
    }
}

/// The class as capacity x duration, the way the page and Help write it — never as a kind.
pub fn class_label(t: NodeTraits) -> &'static str {
    use NodeCapacity::{MultiSample, SingleSample, Storage, Trash};
    use NodeDuration::{LongDuration, ShortDuration};
    match (t.capacity, t.duration) {
        (SingleSample, ShortDuration) => "Single/Short",
        (SingleSample, LongDuration) => "Single/Long",
        (MultiSample, ShortDuration) => "Multi/Short",
        (MultiSample, LongDuration) => "Multi/Long",
        (Trash, _) => "Trash",
        (Storage, _) => "Storage",
    }
}
