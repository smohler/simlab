//! `--size-lab --kind ZONE`: a whole WORKCELL at a time. When the kind names a zone of `--lab`'s
//! lab, the zone's copies (`[[zone]] copies`) grow from one up, its batch limit as the lab states
//! it, and every instrument outside the zone stays as the lab has it. One row per number of
//! copies. A zone's name is read before a type's or a class's of the same spelling.
//!
//! The next copy is wanted when the week was short of the cell: some plate waited while every
//! instrument of one of the zone's kinds was occupied (`shortage.rs`), or some experiment waited
//! at the gate (for a copy with room, or for storage). The rows end there, at the person's
//! `--until`, or at the most instruments allowed, as `bykind` ends.

use super::grow::{busy, ended, Ended, Held, Rung};
use super::needs::Kind;
use super::shortage::short;
use super::{Figures, Stop, Week};
use crate::graph::lab::traits_of;
use lab_manifest::{Manifest, Zone};

/// Is `kind` a zone some bench of `lab` names?
pub(super) fn is_zone(lab: &Manifest, kind: &str) -> bool {
    lab.benches.iter().any(|b| b.zone.as_deref() == Some(kind.trim()))
}

/// Every lab with 1, 2, ... copies of `zone`, handed to `seen`.
pub(super) fn grow(week: &Week, lab: &Manifest, zone: &str, (most, stop): (usize, Stop), mut seen: impl FnMut(Rung)) -> Result<Ended, String> {
    let zone = zone.trim();
    for n in 1.. {
        let rung = rung(week, zone, with(lab, zone, n))?;
        let end = ended(&rung, most, stop)?;
        seen(rung);
        if let Some(e) = end {
            return Ok(e);
        }
    }
    unreachable!("the loop ends at the limit")
}

/// The lab with `zone` at its copies, measured: one row, `instruments` its copies and `busy_pct`
/// that of its busiest kind.
fn rung(week: &Week, zone: &str, lab: Manifest) -> Result<Rung, String> {
    let (graph, results) = week.run_on(&lab)?;
    let kinds = kinds(&lab, zone);
    let waited = results.experiments.iter().any(|o| o.backlog_time > 1e-6);
    let next = (waited || short(&kinds, &graph, &results).contains(&true)).then_some(0);
    let busy_pct = kinds.iter().map(|k| busy(k, &results)).fold(0.0, f64::max);
    let copies = lab.zone(zone).map_or(1, |z| z.copies);
    let held = vec![Held { name: zone.to_string(), instruments: copies, busy_pct }];
    Ok(Rung { instruments: lab.built_count(), kinds: held, figures: Figures::of(&results), next, lab })
}

/// Each kind of instrument the zone's benches hold, once.
fn kinds(lab: &Manifest, zone: &str) -> Vec<Kind> {
    let mut out: Vec<Kind> = Vec::new();
    let held = lab.benches.iter().filter(|b| b.zone.as_deref() == Some(zone)).flat_map(|b| &b.instruments);
    for k in held.map(|i| Kind { class: traits_of(i), instrument_type: i.instrument_type.clone() }) {
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

/// `lab` with `n` copies of `zone`, its table's batch limit kept.
fn with(lab: &Manifest, zone: &str, n: usize) -> Manifest {
    let mut out = lab.clone();
    match out.zones.iter_mut().find(|z| z.name == zone) {
        Some(z) => z.copies = n,
        None => out.zones.push(Zone { copies: n, ..Zone::named(zone) }),
    }
    out
}
