//! The manifest's shape. Every struct denies unknown fields: a misspelled
//! `procesing_time` must be an error, not an instrument silently left on its default.

use serde::{Deserialize, Serialize};

use crate::timing::Timing;

/// A whole lab. Benches appear in file order, and so do the instruments on each.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    #[serde(default)]
    pub lab: Lab,
    #[serde(default)]
    pub transit: Transit,
    /// `[[bench]]` in the file: one table per bench, singular, as a TOML reader expects.
    #[serde(rename = "bench", default)]
    pub benches: Vec<Bench>,
    /// The people who load and unload attended instruments (issue #28). Absent: as many as
    /// needed, whenever needed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operators: Option<crate::ops::Operators>,
    /// `[[zone]]` in the file: what a zone is beyond its benches, its copies and its batch limit
    /// (`zone.rs`). Absent: every zone is plain.
    #[serde(rename = "zone", default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<crate::zone::Zone>,
    /// `[[carrier]]` in the file: the robots and people that carry plates (`carry.rs`). Absent:
    /// as many as needed, whenever needed, and a move takes only its transit time.
    #[serde(rename = "carrier", default, skip_serializing_if = "Vec::is_empty")]
    pub carriers: Vec<crate::carry::Carrier>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lab {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The instrument types that perform a generated experiment's measurement, in the lab's own
    /// words (`measure = ["Plate reader", "Stacker reader"]`), of any class. Absent: it measures at
    /// any Single/Long instrument, as it always has (`validate.rs` checks each type is held).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<Vec<String>>,
}

/// Minutes to move a sample between two instruments. `None` leaves the choice to the
/// consumer (the simulator keeps its own `i2i_time` / `b2b_time`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within_bench: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub between_benches: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bench {
    pub name: String,
    #[serde(default)]
    pub instruments: Vec<Instrument>,
    /// The zone it belongs to, a pod say (issue #30): an experiment that names a zone uses only
    /// the instruments of that zone and of benches in no zone (a shared bay). Absent: no zone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
}

/// One instrument. Its class is the cross product `capacity` × `duration` — the same four
/// bins the statistical facility uses (Single/Short, Single/Long, Multi/Short, Multi/Long) —
/// plus the two roles that work on no plate, storage and trash, stated outright rather than
/// inferred from what the instrument is called. Storage is `capacity = "storage"`, never a
/// Single/Short instrument: Single/Short is a processing class like the other three.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instrument {
    /// A label. Nothing reads it but a person.
    pub name: String,
    pub capacity: Capacity,
    /// Required for `single` and `multi`, refused for `storage` and `trash` (see `validate.rs`). It names
    /// the BIN, not the time: a `short` instrument may take as long as `processing_time` says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<Duration>,
    /// What kind of instrument it is within its class ("Incubator", "Plate reader"), in the lab's
    /// own words: a step may require one by its type. Which incubator it is, a Cytomat say, belongs
    /// in `name`. Absent = any step of the class may use it.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub instrument_type: Option<String>,
    /// Absent means "I don't know yet": the consumer falls back to whatever default it
    /// holds for this class, so a lab can be laid out first and timed later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub processing_time: Option<Timing>,
    /// When it may START work, `"HH:MM-HH:MM"` (issue #25): its own hours, in place of the
    /// lab's (`open_hour`/`close_hour`). An unattended imager can work round the clock while the
    /// people who load a liquid handler keep office hours. Absent: the lab's hours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<String>,
    /// Start a step only if its planned minutes END within the instrument's hours: nobody is
    /// there to take it off after they close. Needs `hours`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub finish_in_hours: bool,
    /// Its own chance of failing a step, 0 to 1, in place of the run's `fail_rate` (issue #29):
    /// 0 for an instrument that has not failed. Absent: the run's, unless it states `mtbf`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fail_rate: Option<f64>,
    /// Mean minutes of CALENDAR time between breakdowns, whatever it runs: "about once a month".
    /// An instrument that states it fails by the clock and draws no per-step failure unless it
    /// also states `fail_rate`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mtbf: Option<f64>,
    /// Minutes a failure keeps it down, or a distribution of them, in place of the run's
    /// `downtime`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repair: Option<Timing>,
    /// A preparation paid before a run when none is good (issue #26): `{ minutes = 36.8, items =
    /// 10, until_close = true }` is a reagent made for up to 10 plates and thrown away at night.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<crate::ops::Setup>,
    /// Items one run takes together, from different experiments (a `multi` instrument only): two
    /// plates sharing one analyzer plate, one load and one run time. Absent: one experiment's
    /// plates at a time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch: Option<usize>,
    /// Minutes an under-full batch waits for more before it starts anyway, counted from when
    /// its first entry joined (issue #41): a stainer that runs a full rack, or what it has by then.
    /// Absent: a run starts with whoever is there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_wait: Option<f64>,
    /// Minutes of attended work an operator does at the START of each run (a hand-off onto the
    /// deck), and at its END (taking it off); the run waits for an operator for each (#28).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unload: Option<f64>,
    /// Plates a STORAGE instrument (`capacity = "storage"`) holds, in place of the run's
    /// `storage_capacity` (issue #37): a 20-plate incubator beside a 200-tube fridge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holds: Option<usize>,
    /// Plates that may wait beside it, in a hotel at the instrument (`carry.rs`): 0 for an
    /// instrument with no room beside it. Absent: any number may wait.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<usize>,
    /// A plate HOTEL beside it of this many slots (`carry.rs`), served by the instrument's own
    /// arm and shared by the plates waiting to go in and the finished ones waiting for a carrier.
    /// Absent: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotel: Option<usize>,
    /// Minutes one move of the hotel's arm takes, a load between a slot and the instrument.
    /// Absent: [`crate::DEFAULT_HOTEL_ARM`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotel_arm: Option<f64>,
}

/// How many plates an instrument works on at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Capacity {
    /// One plate at a time.
    Single,
    /// A batch of plates together.
    Multi,
    /// Disposal: outside the 2×2, and takes no `duration`.
    Trash,
    /// Where every experiment starts and ends: outside the 2×2, and takes no `duration`.
    Storage,
}

/// Which duration bin an instrument belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Duration {
    Short,
    Long,
}

impl Capacity {
    pub const fn name(self) -> &'static str {
        match self {
            Capacity::Single => "single",
            Capacity::Multi => "multi",
            Capacity::Trash => "trash",
            Capacity::Storage => "storage",
        }
    }
}

impl Duration {
    pub const fn name(self) -> &'static str {
        match self {
            Duration::Short => "short",
            Duration::Long => "long",
        }
    }
}

impl Instrument {
    /// An instrument with no name, class or time yet and every operational field at its default:
    /// what a literal fills in with `..Instrument::plain()`.
    pub fn plain() -> Self {
        Self { name: String::new(), capacity: Capacity::Single, duration: None, instrument_type: None, processing_time: None, hours: None, finish_in_hours: false, fail_rate: None, mtbf: None, repair: None, setup: None, batch: None, batch_wait: None, load: None, unload: None, holds: None, stack: None, hotel: None, hotel_arm: None }
    }
}

impl Manifest {
    /// Every instrument in the lab with the index of its bench, bench by bench, in file order.
    pub fn instruments(&self) -> impl Iterator<Item = (usize, &Instrument)> {
        self.benches
            .iter()
            .enumerate()
            .flat_map(|(b, bench)| bench.instruments.iter().map(move |i| (b, i)))
    }
}
