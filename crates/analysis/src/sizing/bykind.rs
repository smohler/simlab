//! `--size-lab --kind NAME` (issue #32): ONE kind of instrument at a time, on the lab the person
//! has (`--lab`). Every bench that holds the kind gets n of it, from one up, while every other
//! instrument stays as the lab has it (the person gives them room to spare). So it sizes
//! "imagers per bench": each bench that holds the kind holds n. The n-th instrument on a bench
//! is the bench's first of the kind again, timed and operated as it is, and named after it. The
//! kind is a type ("Imager") or, for untyped instruments, a class ("Multi/Short"). It stops where
//! the person's `--until` says, at the most instruments allowed, or when the kind was no longer
//! short. A kind that names a zone grows the zone's copies instead (`bycell.rs`).

use super::grow::{busy, ended, Ended, Held, Rung};
use super::needs::Kind;
use super::shortage::short;
use super::{Figures, Stop, Week};
use crate::graph::{lab::traits_of, same_type};
use crate::protocol::class_label;
use lab_manifest::{Instrument, Manifest};

/// Every lab with 1, 2, ... of `kind` on each bench that holds it (of a zone named `kind`, 1, 2, ...
/// copies), handed to `seen`.
pub fn grow(week: &Week, kind: &str, (most, stop): (usize, Stop), mut seen: impl FnMut(Rung)) -> Result<Ended, String> {
    let lab = week.lab.ok_or("--kind sizes one kind on the lab you have: give it with --lab")?;
    if super::bycell::is_zone(lab, kind) {
        return super::bycell::grow(week, lab, kind, (most, stop), seen);
    }
    let model = lab.instruments().map(|(_, i)| i).find(|i| is(i, kind)).ok_or_else(|| format!("the lab has no instrument of kind \"{kind}\""))?;
    let k = Kind { class: traits_of(model), instrument_type: model.instrument_type.clone() };
    for n in 1.. {
        let rung = rung(week, (&k, kind), with(lab, kind, n))?;
        let end = ended(&rung, most, stop)?;
        seen(rung);
        if let Some(e) = end {
            return Ok(e);
        }
    }
    unreachable!("the loop ends at the limit")
}

/// The lab with `kind` measured: its one kind's row, and the next is one more per bench.
fn rung(week: &Week, (k, kind): (&Kind, &str), lab: Manifest) -> Result<Rung, String> {
    let (graph, results) = week.run_on(&lab)?;
    let count = lab.instruments().filter(|(_, i)| is(i, kind)).count();
    let held = vec![Held { name: kind.to_string(), instruments: count, busy_pct: busy(k, &results) }];
    let next = short(std::slice::from_ref(k), &graph, &results)[0].then_some(0);
    Ok(Rung { instruments: lab.instruments().count(), kinds: held, figures: Figures::of(&results), next, lab })
}

/// Is `i` of `kind`: its type, or its class when it has none?
fn is(i: &Instrument, kind: &str) -> bool {
    match i.instrument_type.as_deref() {
        Some(t) => same_type(t, kind),
        None => class_label(traits_of(i)).eq_ignore_ascii_case(kind.trim()),
    }
}

/// `lab` with `n` of `kind` on each bench that holds any, each a copy of the bench's first.
fn with(lab: &Manifest, kind: &str, n: usize) -> Manifest {
    let mut out = lab.clone();
    for bench in &mut out.benches {
        let Some(at) = bench.instruments.iter().position(|i| is(i, kind)) else { continue };
        let model = bench.instruments[at].clone();
        bench.instruments.retain(|i| !is(i, kind));
        let copies = (1..=n).map(|c| Instrument { name: format!("{} {c}", model.name), ..model.clone() });
        bench.instruments.splice(at..at, copies);
    }
    out
}
