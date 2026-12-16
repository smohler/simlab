//! `[[zone]]`: what a zone of benches IS, beyond the benches that name it. A zone with `copies`
//! is a WORKCELL repeated: the simulator builds its benches that many times over, and an
//! experiment of the zone is kept in ONE copy from admission to the end. `batches` is how many
//! experiments one copy holds in progress at once (a deck that holds one batch's labware holds
//! one). A zone with no table, or `copies = 1` and no `batches`, is a plain zone, as before.
//!
//! ```toml
//! [[zone]]
//! name = "cell"
//! copies = 3     # the zone's benches, three times over
//! batches = 1    # experiments in progress in one copy at once; absent: any
//! ```

use serde::{Deserialize, Serialize};

use crate::model::{Bench, Manifest};

/// One `[[zone]]` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    /// The zone, as its benches' `zone` names it.
    pub name: String,
    /// How many copies of the zone's benches the lab holds; 1 when absent.
    #[serde(default = "one")]
    pub copies: usize,
    /// Experiments in progress in one copy at once, from admission until they leave. Absent: any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batches: Option<usize>,
}

fn one() -> usize {
    1
}

impl Zone {
    /// A plain table: one copy, no batch limit.
    pub fn named(name: &str) -> Self {
        Self { name: name.to_string(), copies: 1, batches: None }
    }
}

impl Manifest {
    /// The `[[zone]]` table named `name`, if the lab states one.
    pub fn zone(&self, name: &str) -> Option<&Zone> {
        self.zones.iter().find(|z| z.name == name)
    }

    /// How many times `bench` is built: its zone's `copies`, else once.
    pub fn copies_of(&self, bench: &Bench) -> usize {
        bench.zone.as_deref().and_then(|z| self.zone(z)).map_or(1, |z| z.copies)
    }

    /// Instruments in the lab as built, every copy of a zone's benches counted.
    pub fn built_count(&self) -> usize {
        self.benches.iter().map(|b| b.instruments.len().saturating_mul(self.copies_of(b))).fold(0, usize::saturating_add)
    }
}

/// Every table names a zone some bench has, once, with at least one copy and one batch.
pub(crate) fn check(m: &Manifest) -> Result<(), String> {
    for (i, z) in m.zones.iter().enumerate() {
        table(m, z).map_err(|why| format!("[[zone]] #{} ('{}'): {why}", i + 1, z.name))?;
        if m.zones[..i].iter().any(|o| o.name == z.name) {
            return Err(format!("[[zone]] '{}' is stated twice", z.name));
        }
    }
    Ok(())
}

fn table(m: &Manifest, z: &Zone) -> Result<(), String> {
    if z.name.trim().is_empty() {
        return Err("a blank name".into());
    }
    if z.copies == 0 {
        return Err("copies must be at least 1".into());
    }
    if z.batches == Some(0) {
        return Err("batches must be at least 1 (leave it out for any number)".into());
    }
    if !m.benches.iter().any(|b| b.zone.as_deref() == Some(z.name.as_str())) {
        return Err(format!("no bench is in zone \"{}\"", z.name));
    }
    Ok(())
}
