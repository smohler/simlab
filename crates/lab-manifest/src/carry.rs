//! Who carries plates between instruments, and how many plates may wait beside an instrument.
//!
//! `[[carrier]]` (one table per kind of carrier) names robots or people that move plates: each
//! unit carries one load (a plate, or the plates of one multi-plate step) at a time, travels empty
//! to the pickup and loaded to the destination at the lab's `[transit]` times, and works only in
//! its `hours` (a person's shift; absent: always). `benches` limits a carrier to those benches (a
//! robot arm on a work cell); absent, it serves the whole lab. A lab that states no carrier has
//! as many as needed, whenever needed, and a move takes only its transit time.
//!
//! An instrument's `stack` is how many plates may wait beside it to go in. Absent: any number
//! may wait, as before. It needs a carrier: without carriers a move takes only its transit and
//! nobody holds a plate that finds no room.
//!
//! An instrument's `hotel` is a plate hotel of that many slots beside it, served by the
//! instrument's own arm, which a carrier never waits for: a slot takes a plate waiting to go in
//! or a finished plate waiting for a carrier, so the finished plate leaves the instrument without
//! one. `hotel_arm` is the minutes one move of that arm takes (absent: [`DEFAULT_HOTEL_ARM`]).
//! An instrument states a `stack` or a `hotel`, not both (a hotel already holds the plates
//! waiting), and a hotel needs a carrier as a stack does.
//!
//! ```toml
//! [[carrier]]
//! name = "Arm"
//! kind = "robot"        # or "person"
//! count = 1
//! benches = ["Prep"]    # absent: every bench
//! hours = "08:00-18:00" # absent: always
//! ```

use serde::{Deserialize, Serialize};

use crate::model::{Capacity, Instrument, Manifest};

/// Minutes one move of a hotel's arm takes when the instrument states no `hotel_arm`.
pub const DEFAULT_HOTEL_ARM: f64 = 0.5;

/// Robots or people that carry plates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CarrierKind {
    Robot,
    Person,
}

impl CarrierKind {
    pub const fn name(self) -> &'static str {
        match self {
            CarrierKind::Robot => "robot",
            CarrierKind::Person => "person",
        }
    }
}

/// One kind of carrier and how many of it the lab has.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Carrier {
    pub name: String,
    pub kind: CarrierKind,
    pub count: usize,
    /// The benches it serves, by name. Absent: every bench.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub benches: Option<Vec<String>>,
    /// When it works, `"HH:MM-HH:MM"`. Absent: always.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<String>,
}

impl Carrier {
    /// Does it serve the bench named `bench`?
    pub fn serves(&self, bench: &str) -> bool {
        self.benches.as_ref().is_none_or(|b| b.iter().any(|x| x == bench))
    }
}

/// Every carrier checked against the lab (`table`), each name once; no `stack` or `hotel` without a carrier
/// (it is the carriers that hold a plate at a full instrument); and, when any is stated,
/// every bench and every pair of benches served by one carrier, or the refusal names the bench or
/// the pair: a plate there, or between them, could never move. Every pair, zones too: an
/// experiment in no zone may use the instruments of any.
pub(crate) fn check(m: &Manifest) -> Result<(), String> {
    for (i, c) in m.carriers.iter().enumerate() {
        table(m, c).map_err(|why| format!("[[carrier]] '{}': {why}", c.name))?;
        if m.carriers[..i].iter().any(|o| o.name == c.name) {
            return Err(format!("[[carrier]] '{}' is stated twice", c.name));
        }
    }
    stack_alone(m)?;
    match unserved(m) {
        Some((a, b)) if a == b => Err(format!("no [[carrier]] serves bench {a}: every bench needs one when any carrier is stated")),
        Some((a, b)) => Err(format!("no [[carrier]] serves both bench {a} and bench {b}, so a plate could never move between them; add one that serves both (leave out benches to serve every bench)")),
        None => Ok(()),
    }
}

/// A `stack` or a `hotel` on a lab with no carrier, which nothing would read.
fn stack_alone(m: &Manifest) -> Result<(), String> {
    let stacked = m.benches.iter().flat_map(|b| b.instruments.iter().map(move |i| (b, i))).find(|(_, i)| i.stack.is_some() || i.hotel.is_some());
    let what = |i: &Instrument| if i.stack.is_some() { "stack" } else { "hotel" };
    match stacked {
        Some((b, i)) if m.carriers.is_empty() => Err(format!("bench '{}', instrument '{}': {} needs a [[carrier]]: without carriers a move takes only its transit and nobody holds a plate at a full instrument", b.name, i.name, what(i))),
        _ => Ok(()),
    }
}

/// The first pair of benches no one carrier serves; none without carriers.
fn unserved(m: &Manifest) -> Option<(&str, &str)> {
    if m.carriers.is_empty() {
        return None;
    }
    let names: Vec<&str> = m.benches.iter().map(|b| b.name.as_str()).collect();
    let pairs = names.iter().enumerate().flat_map(|(i, a)| names[i..].iter().map(move |b| (*a, *b)));
    let served = |a: &str, b: &str| m.carriers.iter().any(|c| c.serves(a) && c.serves(b));
    pairs.into_iter().find(|(a, b)| !served(a, b))
}

fn table(m: &Manifest, c: &Carrier) -> Result<(), String> {
    if c.name.trim().is_empty() {
        return Err("a blank name".into());
    }
    if c.count == 0 || c.count > crate::MOST_INSTRUMENTS {
        return Err(format!("count must be from 1 to {}, got {}", crate::MOST_INSTRUMENTS, c.count));
    }
    if let Some(h) = &c.hours {
        crate::ops::parse_hours(h)?;
    }
    let missing: Vec<&str> = c.benches.iter().flatten().map(String::as_str).filter(|b| !m.benches.iter().any(|x| x.name == *b)).collect();
    match (&c.benches, missing.is_empty()) {
        (Some(b), _) if b.is_empty() => Err("benches is empty; leave it out to serve every bench".into()),
        (_, false) => Err(format!("names bench {}, which the lab does not have", missing.join(", "))),
        _ => Ok(()),
    }
}

/// `stack` and `hotel` belong to an instrument that works on plates, of any class (a Single/Short
/// reader as much as a Multi/Long one): not to storage (`capacity = "storage"`), whose own room is
/// `holds`, nor to a disposal point. Then [`hotel`].
pub(crate) fn stack(inst: &Instrument) -> Result<(), String> {
    let what = if inst.stack.is_some() { "stack" } else { "hotel" };
    match inst.stack.or(inst.hotel) {
        Some(_) if inst.capacity == Capacity::Storage => Err(format!("{what} is for an instrument that works on plates; storage states holds")),
        Some(_) if inst.capacity == Capacity::Trash => Err(format!("{what} is for an instrument that works on plates, not a disposal point")),
        _ => hotel(inst),
    }
}

/// A `hotel` has a slot or more and no `stack` beside it; `hotel_arm` is 0 or more minutes, and
/// only with a hotel.
fn hotel(inst: &Instrument) -> Result<(), String> {
    let arm = inst.hotel_arm.is_some_and(|m| !m.is_finite() || m < 0.0);
    match (inst.hotel, inst.stack) {
        (Some(0), _) => Err("hotel needs 1 slot or more; an instrument with no room beside it states stack = 0".into()),
        (Some(_), Some(_)) => Err("states both stack and hotel; a hotel already holds the plates waiting to go in, so state one".into()),
        (None, _) if inst.hotel_arm.is_some() => Err("hotel_arm is the minutes of a hotel's arm; it needs a hotel".into()),
        _ if arm => Err(format!("hotel_arm must be 0 or more minutes, got {}", inst.hotel_arm.unwrap_or_default())),
        _ => Ok(()),
    }
}
