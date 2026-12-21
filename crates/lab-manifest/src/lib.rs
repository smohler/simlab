//! A lab manifest: every bench in a facility, every instrument on each bench, and how
//! long each instrument takes to do its work.
//!
//! The statistical facility (`bpa_num` × `ipb_num`, `dist_balance`, `node_type_ratios`)
//! is a quick approximation. A manifest is the opposite end: the user states the lab
//! they actually have, instrument by instrument.
//!
//! ```toml
//! [lab]
//! name = "Screening Lab"
//! measure = ["Plate reader"]    # optional: the types that measure a generated experiment
//!
//! [transit]                 # minutes; both optional
//! within_bench = 0.5
//! between_benches = 3.0
//!
//! [[bench]]
//! name = "Prep"
//! instruments = [
//!   { name = "Plate Hotel", capacity = "storage", processing_time = 1.0 },
//!   { name = "96-head Pipettor", capacity = "multi", duration = "long", type = "Liquid handler", processing_time = { distribution = "normal", mean = 12.0, std_dev = 1.5 } },
//!   { name = "Absorbance Reader", capacity = "single", duration = "short", type = "Plate reader", processing_time = 6 },
//!   { name = "Waste", capacity = "trash" },
//! ]
//! ```
//!
//! An instrument's class is `capacity` ([`Capacity`]: single | multi | storage | trash) ×
//! `duration` ([`Duration`]: short | long), stated, never inferred. Single and multi make the four
//! processing classes of the 2×2: Single/Short, Single/Long, Multi/Short and Multi/Long. Storage,
//! where every experiment starts and ends, and trash work on no plate and take no `duration`.
//! `processing_time` says how long it actually takes, as minutes or as a distribution (see
//! [`Timing`]). An instrument's `name` is a label and nothing else: two instruments may share one,
//! and no behavior reads it. Its optional `type` is not: a type is a pool within a class, and
//! instruments of one class but different types do not stand in for each other, for a step that
//! names a type.
//!
//! `[lab] measure` ([`Lab::measure`]) names the instrument types that measure a generated
//! experiment, whatever their class; each must be stated by a single or multi instrument of the
//! lab. Absent, a generated experiment is measured at any Single/Long instrument.
//!
//! This crate parses and validates the DESCRIPTION. Whether a described lab can run a
//! given workload is the simulator's question, not this crate's.

mod carry;
mod error;
mod model;
mod ops;
mod timing;
mod validate;
mod write;
mod zone;

pub use carry::{Carrier, CarrierKind, DEFAULT_HOTEL_ARM};
pub use error::Error;
pub use model::{Bench, Capacity, Duration, Instrument, Lab, Manifest, Transit};
pub use ops::{parse_hours, Operators, Setup};
pub use timing::{Distribution, Timing};
pub use write::to_toml;
pub use zone::Zone;

/// The most instruments one lab may declare (issue #62). The facility graph is fully connected,
/// so memory grows with the square of this; it is 2.5 times what the page still computes in the
/// browser (400) and over four times the largest example lab.
pub const MOST_INSTRUMENTS: usize = 1_000;

/// The most plates one storage instrument may hold (`holds`, and the parameters'
/// `storage_capacity`), so the lab's slot total cannot overflow.
pub const MOST_HOLDS: usize = 1_000_000;

/// Parse and validate a manifest from TOML text.
pub fn parse(text: &str) -> Result<Manifest, Error> {
    let manifest: Manifest = toml::from_str(text).map_err(Error::Parse)?;
    validate::check(&manifest)?;
    Ok(manifest)
}

/// Validate a manifest that arrived some other way than as TOML text — as JSON from the
/// web editor, say. [`parse`] already does this; a deserialized `Manifest` has not been.
pub fn validate(manifest: &Manifest) -> Result<(), Error> {
    validate::check(manifest)
}

/// Read, parse and validate a manifest file.
pub fn load(path: &std::path::Path) -> Result<Manifest, Error> {
    let text = std::fs::read_to_string(path)
        .map_err(|source| Error::Io { path: path.to_path_buf(), source })?;
    parse(&text)
}
