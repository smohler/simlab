//! A step's `kind` both ways: the file's class name to `NodeTraits` ([`kind_from_name`]) and back
//! ([`class_label`]), the class as the page and Help state it. Moved out of `protocol.rs`
//! (unchanged) when export needed the inverse beside it, so the two directions of one table live
//! in one place.
//!
//! A step names its CLASS (#131): capacity x duration, `Single/Long`, `Multi/Short`, ..., or one
//! of the two roles, `Storage` and `Trash`. A file used to name instrument words instead
//! (`liquid` for Multi/Short, `liquidslow` for Multi/Long, `incubate` and `measure` for
//! Single/Long), which stopped matching the instruments when liquid handlers became Multi/Long
//! (#126), and had none for Single/Short. They are refused, naming the classes. The fleet still
//! registers its containers under those words, so [`device_kind`] keeps them for the census only.

use crate::graph::{MEASUREMENT_TRAITS, NodeCapacity, NodeDuration, NodeTraits, SINGLE_SHORT_TRAITS, STORAGE_TRAITS, TRASH_TRAITS};

/// The step kinds a file states, in the order a refusal lists them: the class labels as the
/// manifest's capacity x duration reads them, and the two roles. Any case; spaces around the slash
/// are allowed (issue #34). Storage is its own capacity, so Single/Short is a processing class (a
/// plate reader), not storage.
pub(super) const CLASSES: [&str; 6] = ["Single/Short", "Single/Long", "Multi/Short", "Multi/Long", "Trash", "Storage"];

/// The instrument words a file once named a class by, refused since #131.
pub(super) const RETIRED: [&str; 5] = ["liquid", "liquidfast", "liquidslow", "incubate", "measure"];

/// A file's step kind as the class it names; an old instrument word, or anything else, refused
/// with the classes a step may name.
pub fn kind_from_name(name: &str) -> Result<NodeTraits, String> {
    if let Some(class) = class_kind(name) {
        return Ok(class);
    }
    let classes = CLASSES.join(", ");
    if RETIRED.contains(&name.trim().to_lowercase().as_str()) {
        return Err(format!("kind '{name}' names an instrument, not a class; a step names its class: {classes} (any case)"));
    }
    Err(format!("unknown kind '{name}'; a step names its class: {classes} (any case)"))
}

/// A class as the fleet registers a container under it (`DEVICE_TYPE`, `net/bridge`'s
/// `lab.rs`): the instrument words a file no longer reads, or a class label.
///
/// `pub` since S-167: `fidelity::census` compares a deployed device's `DEVICE_TYPE` against a
/// node's traits through this table rather than a second one — a private copy is how the two
/// vocabularies would come to disagree.
pub fn device_kind(name: &str) -> Result<NodeTraits, String> {
    use NodeCapacity::{MultiSample, SingleSample};
    use NodeDuration::{LongDuration, ShortDuration};
    match name {
        "liquid" | "liquidfast" => Ok(NodeTraits::new(MultiSample, ShortDuration)),
        "liquidslow" => Ok(NodeTraits::new(MultiSample, LongDuration)),
        "incubate" | "measure" => Ok(NodeTraits::new(SingleSample, LongDuration)),
        _ => kind_from_name(name),
    }
}

/// A class label (`multi/short`, any case, spaces around the slash allowed) as the class it is.
fn class_kind(name: &str) -> Option<NodeTraits> {
    let wanted: String = name.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    let classes = [SINGLE_SHORT_TRAITS, MEASUREMENT_TRAITS, NodeTraits::new(NodeCapacity::MultiSample, NodeDuration::ShortDuration), NodeTraits::new(NodeCapacity::MultiSample, NodeDuration::LongDuration), TRASH_TRAITS, STORAGE_TRAITS];
    CLASSES.iter().zip(classes).find(|(c, _)| c.to_lowercase() == wanted).map(|(_, k)| k)
}

/// The class as capacity x duration, the way a file, the page and Help write it — never as a kind.
/// The inverse of [`kind_from_name`].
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
