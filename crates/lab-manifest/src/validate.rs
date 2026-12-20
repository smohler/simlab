//! What TOML's grammar cannot say: a lab has benches, a bench has instruments, a name
//! is not blank, and a time is a time. Every message names WHERE, by bench and
//! instrument name, because a 200-instrument file has no other way to point.

use crate::error::Error;
use crate::model::{Bench, Capacity, Instrument, Manifest, Transit};

pub(crate) fn check(m: &Manifest) -> Result<(), Error> {
    lab(m).map_err(Error::Invalid)
}

fn lab(m: &Manifest) -> Result<(), String> {
    if m.benches.is_empty() {
        return Err("the manifest declares no benches; add at least one [[bench]]".into());
    }
    let count = m.built_count();
    if count > crate::MOST_INSTRUMENTS {
        return Err(format!("the manifest declares {count} instruments; the most a lab may hold is {}", crate::MOST_INSTRUMENTS));
    }
    transit(&m.transit)?;
    m.operators.as_ref().map_or(Ok(()), crate::ops::Operators::check)?;
    crate::zone::check(m)?;
    crate::carry::check(m)?;
    m.benches.iter().enumerate().try_for_each(|(i, b)| bench(i, b))?;
    measure(m)
}

/// `[lab] measure` names at least one type, none blank, and each a type a single or multi
/// instrument of the lab states (case and spaces aside, as a step's type is matched).
fn measure(m: &Manifest) -> Result<(), String> {
    let Some(types) = &m.lab.measure else { return Ok(()) };
    if types.is_empty() {
        return Err("[lab] measure is empty; name the types that measure, or leave it out to measure at any single/long instrument".into());
    }
    let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
    let works = |i: &&Instrument| matches!(i.capacity, Capacity::Single | Capacity::Multi);
    let held = |t: &str| m.instruments().map(|(_, i)| i).filter(works).any(|i| i.instrument_type.as_deref().is_some_and(|u| same(u, t)));
    match types.iter().find(|t| t.trim().is_empty() || !held(t)) {
        Some(t) if t.trim().is_empty() => Err("[lab] measure names a blank type".into()),
        Some(t) => Err(format!("[lab] measure names type \"{t}\", which no single or multi instrument of the lab states")),
        None => Ok(()),
    }
}

fn transit(t: &Transit) -> Result<(), String> {
    let pairs = [("within_bench", t.within_bench), ("between_benches", t.between_benches)];
    for (name, value) in pairs {
        if let Some(v) = value.filter(|v| !v.is_finite() || *v < 0.0) {
            return Err(format!("[transit] {name} must be a non-negative number of minutes, got {v}"));
        }
    }
    Ok(())
}

fn bench(index: usize, b: &Bench) -> Result<(), String> {
    if b.name.trim().is_empty() {
        return Err(format!("bench #{} has a blank name", index + 1));
    }
    if b.instruments.is_empty() {
        return Err(format!("bench '{}' has no instruments", b.name));
    }
    if b.zone.as_deref().is_some_and(|z| z.trim().is_empty()) {
        return Err(format!("bench '{}' has a blank zone", b.name));
    }
    b.instruments.iter().enumerate().try_for_each(|(i, inst)| instrument(b, i, inst))
}

fn instrument(b: &Bench, index: usize, inst: &Instrument) -> Result<(), String> {
    if inst.name.trim().is_empty() {
        return Err(format!("bench '{}': instrument #{} has a blank name", b.name, index + 1));
    }
    class(inst).map_err(|why| format!("bench '{}', instrument '{}': {why}", b.name, inst.name))?;
    if inst.instrument_type.as_deref().is_some_and(|t| t.trim().is_empty()) {
        return Err(format!("bench '{}', instrument '{}': a blank type", b.name, inst.name));
    }
    crate::ops::check(inst).map_err(|why| format!("bench '{}', instrument '{}': {why}", b.name, inst.name))?;
    crate::carry::stack(inst).map_err(|why| format!("bench '{}', instrument '{}': {why}", b.name, inst.name))?;
    let Some(timing) = &inst.processing_time else { return Ok(()) };
    timing
        .check()
        .map_err(|why| format!("bench '{}', instrument '{}': processing_time: {why}", b.name, inst.name))
}

/// The class is stated in full or not at all: `single` and `multi` need a `duration`, and
/// `storage` and `trash` refuse one — neither works on a plate, so no bin names its time.
fn class(inst: &Instrument) -> Result<(), String> {
    let role = matches!(inst.capacity, Capacity::Trash | Capacity::Storage);
    match (inst.duration, role) {
        (Some(d), true) => Err(format!("capacity \"{}\" takes no duration (got \"{}\")", inst.capacity.name(), d.name())),
        (None, false) => Err(format!("capacity \"{}\" needs a duration: \"short\" or \"long\"", inst.capacity.name())),
        _ => Ok(()),
    }
}
