//! A TIMETABLE: a day fixed before it runs.
//!
//! It names each instrument's ENTRIES in the order the instrument serves them. An entry is one
//! visit of a plate (or of a multi-plate step's group) to an instrument, keyed by experiment,
//! plan step, visit and plate ([`Key`]); the instrument whose sequence holds an entry is where
//! the entry is ROUTED ([`Timetable::routes`]), so routing and sequence cannot disagree. It also
//! names the order experiments are ADMITTED to storage, and, when the plan knows them, each
//! entry's planned start (minutes after the day's start; optional, and only a record: a run
//! that follows the timetable keeps its ORDER, not its clock).
//!
//! Nothing here knows how a timetable is made or followed: the engine records any rule's run as
//! one (`scheduler::planned`) and follows one; a planner may produce one. Saved as JSON
//! ([`Timetable::to_json`], [`Timetable::save`]) so a day is planned once and run many times.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Why a plate is at an instrument. Trash has no queue (disposal is instantaneous), so it is not
/// a visit. Moved here from the engine's `core/entry.rs`, which re-exports it (behaviour-preserving).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Visit {
    /// Out of storage, at the plate's own storage node (the one holding its slot).
    Retrieve,
    /// A planned processing step.
    Process,
    /// The planned measurement step.
    Measure,
    /// A pass back through the plate's storage node between two steps on one instrument.
    Park,
    /// Back into storage at the plate's own storage node.
    Return,
}

impl Visit {
    /// Retrieve, Park and Return happen at the plate's OWN storage node, where its slot is: they
    /// are never routed, and a failure there is waited out in place.
    pub fn pinned(self) -> bool {
        matches!(self, Visit::Retrieve | Visit::Park | Visit::Return)
    }
}

/// One entry: experiment `exp`'s plan step `step`, as `visit`, for `plate` (`None`: the step's
/// whole group, on a multi-plate instrument). For a storage visit, `step` is the step it serves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Key {
    pub exp: usize,
    pub step: u16,
    pub visit: Visit,
    pub plate: Option<u16>,
}

/// An entry in an instrument's sequence, with its planned start if the plan knows it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Planned {
    pub key: Key,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<f64>,
}

/// A day's plan: see the module header.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Timetable {
    /// What made it: the rule whose run was recorded, or the planner.
    pub source: String,
    /// Each instrument's entries, by node id, in the order it serves them.
    pub sequences: BTreeMap<usize, Vec<Planned>>,
    /// Experiments in the order they are admitted to storage.
    pub admission: Vec<usize>,
}

impl Timetable {
    /// An empty timetable made by `source`.
    pub fn new(source: impl Into<String>) -> Self {
        Self { source: source.into(), ..Self::default() }
    }

    /// `node` serves `key` after everything already in its sequence.
    pub fn push(&mut self, node: usize, key: Key, start: Option<f64>) {
        self.sequences.entry(node).or_default().push(Planned { key, start });
    }

    /// `exp` is admitted after every experiment already in the admission order.
    pub fn admit(&mut self, exp: usize) {
        self.admission.push(exp);
    }

    /// `node`'s sequence (empty when the plan gives it nothing).
    pub fn sequence(&self, node: usize) -> &[Planned] {
        self.sequences.get(&node).map_or(&[], Vec::as_slice)
    }

    /// Where each entry is routed: the instrument whose sequence holds it.
    pub fn routes(&self) -> HashMap<Key, usize> {
        self.sequences.iter().flat_map(|(&n, seq)| seq.iter().map(move |p| (p.key, n))).collect()
    }

    /// How many entries the timetable places.
    pub fn len(&self) -> usize {
        self.sequences.values().map(Vec::len).sum()
    }

    /// Does it place no entry?
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The timetable as JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a timetable is plain data")
    }

    /// A timetable read from JSON, refused when it routes one entry to two instruments or admits
    /// one experiment twice. `Err` is the message, fit to print.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let t: Self = serde_json::from_str(text).map_err(|e| format!("not a timetable: {e}"))?;
        t.check()?;
        Ok(t)
    }

    /// Write it to `path` as JSON.
    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        std::fs::write(path, self.to_json()).map_err(|e| format!("cannot write {}: {e}", path.display()))
    }

    /// Read one from `path`.
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        Self::from_json(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Each entry routed to one instrument only, each experiment admitted once.
    fn check(&self) -> Result<(), String> {
        let mut at: HashMap<Key, usize> = HashMap::new();
        for (&n, seq) in &self.sequences {
            for p in seq {
                if let Some(m) = at.insert(p.key, n).filter(|&m| m != n) {
                    return Err(format!("entry {:?} is routed to both node {m} and node {n}", p.key));
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        match self.admission.iter().find(|e| !seen.insert(**e)) {
            Some(e) => Err(format!("experiment {e} is admitted twice")),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "timetabletests.rs"]
mod tests;
