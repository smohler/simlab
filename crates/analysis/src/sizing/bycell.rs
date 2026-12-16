//! `--size-lab --kind ZONE`: a whole WORKCELL at a time. When the kind names a zone of `--lab`'s
//! lab, the zone's copies (`[[zone]] copies`) grow from one up, its batch limit as the lab states
//! it, and every instrument outside the zone stays as the lab has it. One row per number of
//! copies. A zone's name is read before a type's or a class's of the same spelling.
//!
//! The next copy is wanted when the week was short of the cell: some plate waited while every
//! instrument of one of the zone's kinds was occupied (`shortage.rs`), or some experiment waited
//! at the gate (for a copy with room, or for storage). The rows end there, at the person's
//! `--until`, or at the most instruments allowed, as `bykind` ends.

use super::grow::{busy, ended, Ended, Held, Rung, Step};
use super::needs::Kind;
use super::shortage::short;
use super::{Figures, Stop, Week};
use crate::graph::lab::traits_of;
use lab_manifest::{Manifest, Zone};

/// Is `kind` a zone some bench of `lab` names?
pub(super) fn is_zone(lab: &Manifest, kind: &str) -> bool {
    lab.benches.iter().any(|b| b.zone.as_deref() == Some(kind.trim()))
}

/// Every zone some bench of `lab` names, once, in the order the benches first name it: the zones a
/// front end can offer to grow.
pub fn zones(lab: &Manifest) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for z in lab.benches.iter().filter_map(|b| b.zone.as_deref()) {
        if !out.iter().any(|o| o == z) {
            out.push(z.to_string());
        }
    }
    out
}

/// Every lab with 1, 2, ... copies of `zone`, handed to `seen`.
pub(super) fn grow(week: &Week, lab: &Manifest, zone: &str, (most, stop): (usize, Stop), mut seen: impl FnMut(Rung)) -> Result<Ended, String> {
    let mut n = 1;
    loop {
        let s = step_until(week, (lab, zone), n, (most, stop))?;
        seen(s.rung);
        if let Some(e) = s.ended {
            return Ok(e);
        }
        n += 1;
    }
}

/// The lab on hand with `copies` of `zone`, and what follows it: `[copies + 1]`, or why it is the
/// last. A caller that wants to be heard between rows (the page's worker) asks for one at a time.
pub fn step(week: &Week, zone: &str, copies: usize, most: usize) -> Result<Step, String> {
    let lab = week.lab.ok_or("a zone grows on the lab you have")?;
    if !is_zone(lab, zone) {
        return Err(format!("the lab has no zone \"{}\"", zone.trim()));
    }
    step_until(week, (lab, zone), copies, (most, Stop::NothingShort))
}

fn step_until(week: &Week, (lab, zone): (&Manifest, &str), copies: usize, (most, stop): (usize, Stop)) -> Result<Step, String> {
    if copies == 0 {
        return Err("a zone has at least one copy".into());
    }
    let zone = zone.trim();
    let rung = rung(week, zone, with(lab, zone, copies))?;
    let ended = ended(&rung, most, stop)?;
    let next = rung.next.filter(|_| ended.is_none()).map(|_| vec![copies + 1]);
    Ok(Step { rung, next, ended })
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

#[cfg(test)]
mod tests {
    use super::{step, zones};
    use crate::parameters::Parameters;
    use crate::sizing::{grow::Ended, Stop, Week};

    /// The lab of `--size-lab --kind cell`'s CLI test: a cell (hotel, handler, reader) taking one
    /// batch at a time and a bin in no zone, with a second zone, `bay`, after them.
    const LAB: &str = r#"
[[zone]]
name = "cell"
batches = 1
[[bench]]
name = "Cell"
zone = "cell"
instruments = [
  { name = "Hotel", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Handler", capacity = "multi", duration = "short", processing_time = 10.0 },
  { name = "Reader", capacity = "single", duration = "long", processing_time = 30.0 },
]
[[bench]]
name = "Bin"
instruments = [{ name = "Bin", capacity = "trash" }]
[[bench]]
name = "Bay"
zone = "bay"
instruments = [{ name = "Spare", capacity = "single", duration = "short", processing_time = 1.0 }]
"#;

    /// Four plates at 0, each kept in the cell.
    fn file() -> String {
        let one = r#"{"samples":1,"zone":"cell","steps":[{"kind":"liquid","samples":[0],"deps":[]}]}"#;
        format!(r#"{{"experiments":[{}]}}"#, [one; 4].join(","))
    }

    #[test]
    fn the_zones_offered_are_those_the_benches_name() {
        assert_eq!(zones(&lab_manifest::parse(LAB).unwrap()), ["cell", "bay"]);
    }

    /// One row at a time is the row the whole list measures: with 1, 2 and 3 copies some plate
    /// waits at the gate, so the next is one more; with 4 none waits and it ends there. 3
    /// instruments a copy plus the bin and the bay's spare: 5, 8, 11, 14.
    #[test]
    fn a_zone_is_grown_one_copy_at_a_time() {
        let (lab, text) = (lab_manifest::parse(LAB).unwrap(), file());
        let p = Parameters { fail_rate: 0.0, ..Parameters::default() };
        let week = Week { params: &p, experiments: Some(&text), lab: Some(&lab), seed: 7 };
        let mut rows = Vec::new();
        let ended = super::grow(&week, &lab, "cell", (100, Stop::NothingShort), |r| rows.push(r)).unwrap();
        for (i, r) in rows.iter().enumerate() {
            let s = step(&week, "cell", i + 1, 100).unwrap();
            assert_eq!((&s.rung, s.next.is_some()), (r, i + 1 < rows.len()));
        }
        let sizes: Vec<(usize, usize)> = rows.iter().map(|r| (r.kinds[0].instruments, r.instruments)).collect();
        assert_eq!((sizes, ended), (vec![(1, 5), (2, 8), (3, 11), (4, 14)], Ended::NothingShort));
        assert_eq!(step(&week, "cell", 2, 100).unwrap().next, Some(vec![3]));
        assert!(step(&week, "nowhere", 1, 100).unwrap_err().contains("no zone"));
        assert!(step(&week, "cell", 0, 100).is_err());
    }
}
