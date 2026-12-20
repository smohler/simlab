//! What a submitted file must satisfy before it becomes demand. Moved out of `protocol/mod.rs`
//! (behaviour-preserving for the checks that already existed) when rebuild slice 3 added the
//! scheduling labels and their own checks, which took that file past 250 lines.
//!
//! A dep must point STRICTLY BACKWARDS: `depth` is one pass over the step list, the executor
//! walks it in index order, and `wrap` reindexes by +1 — so a forward or self edge is rejected,
//! not sorted around.

use super::{Protocol, Step, kind_from_name};
use crate::paths::DagStep;
use lab_manifest::Timing;

pub(super) fn protocol(p: &Protocol) -> Result<(), String> {
    if p.samples < 1 {
        return Err("samples must be at least 1".to_string());
    }
    if p.samples > crate::parameters::MOST_PLATES {
        return Err(format!("samples {} is more than a run can hold; the most is {}", p.samples, crate::parameters::MOST_PLATES));
    }
    if p.steps.is_empty() {
        return Err("declares no steps".to_string());
    }
    for (i, s) in p.steps.iter().enumerate() {
        step(i, s, p.samples).map_err(|e| format!("step {i}: {e}"))?;
    }
    labels(p)
}

fn step(i: usize, s: &Step, samples: usize) -> Result<(), String> {
    if s.samples.is_empty() {
        return Err("names no samples".to_string());
    }
    if let Some(&bad) = s.samples.iter().find(|&&x| x as usize >= samples) {
        return Err(format!("names sample {bad}, outside 0..{samples}"));
    }
    if let Some(&bad) = s.deps.iter().find(|&&d| d >= i) {
        return Err(format!("depends on step {bad}, which is not earlier than it"));
    }
    if s.instrument_type.as_deref().is_some_and(|t| t.trim().is_empty()) {
        return Err("names a blank type".to_string());
    }
    duration(&s.duration)?;
    window(s)
}

/// A number is 0 or more minutes (0: the instrument's own); a distribution is checked as an
/// instrument's `processing_time` is, and the message names the parameter at fault.
fn duration(d: &Timing) -> Result<(), String> {
    match d {
        Timing::Fixed(m) if *m < 0.0 => Err(format!("duration {m} is negative")),
        Timing::Fixed(_) => Ok(()),
        Timing::Distribution(_) => d.check().map_err(|e| format!("duration: {e}")),
    }
}

/// `max_wait`, `release_at` and `due` are 0 or more minutes; `expires` is more than 0.
fn window(s: &Step) -> Result<(), String> {
    let at_least = |name: &str, v: Option<f64>, zero_ok: bool| match v {
        Some(m) if !(m.is_finite() && (m > 0.0 || zero_ok && m == 0.0)) => {
            Err(format!("{name} {m} must be {} minutes", if zero_ok { "0 or more" } else { "more than 0" }))
        }
        _ => Ok(()),
    };
    at_least("max_wait", s.max_wait, true)?;
    at_least("release_at", s.release_at, true)?;
    at_least("due", s.due, true)?;
    at_least("expires", s.expires, false)
}

/// The scheduling labels: a share of at least one ticket, a positive finite period, and a
/// measured set naming real plates once each.
fn labels(p: &Protocol) -> Result<(), String> {
    if p.tickets == Some(0) {
        return Err("tickets must be at least 1".to_string());
    }
    if let Some(t) = p.period.filter(|t| !(*t > 0.0 && t.is_finite())) {
        return Err(format!("period {t} must be a positive number of minutes"));
    }
    plates(p)
}

/// The plate fields (rebuild slice 4): `measure` and `trash` each name real plates once, no
/// plate is both, and each time list has one non-negative figure per plate.
fn plates(p: &Protocol) -> Result<(), String> {
    let (measure, trash) = (p.measure.as_deref().unwrap_or(&[]), p.trash.as_deref().unwrap_or(&[]));
    named("measure", measure, p.samples)?;
    named("trash", trash, p.samples)?;
    if let Some(both) = trash.iter().find(|t| measure.contains(t)) {
        return Err(format!("sample {both} is both measured and trashed; a discarded plate is never measured"));
    }
    if p.measure_type.as_deref().is_some_and(|t| t.trim().is_empty()) {
        return Err("measure_type is blank".to_string());
    }
    measure_kind(p)?;
    minutes("retrieve_min", p.retrieve_min.as_deref(), p.samples)?;
    minutes("return_min", p.return_min.as_deref(), p.samples)?;
    match p.measure_min {
        Some(m) if !(m >= 0.0 && m.is_finite()) => Err(format!("measure_min {m} must be 0 or more minutes")),
        _ => Ok(()),
    }
}

/// A measurement's `kind` is a class that works on plates: single or multi, never storage or trash.
fn measure_kind(p: &Protocol) -> Result<(), String> {
    let Some(k) = p.measure_kind.as_deref() else { return Ok(()) };
    let class = super::kind_from_name(k).map_err(|e| format!("measure_kind: {e}"))?;
    match class.capacity {
        crate::graph::NodeCapacity::SingleSample | crate::graph::NodeCapacity::MultiSample => Ok(()),
        _ => Err(format!("measure_kind '{k}' is not a class that measures; name a single or multi class")),
    }
}

fn named(field: &str, plates: &[u16], samples: usize) -> Result<(), String> {
    if let Some(&bad) = plates.iter().find(|&&x| x as usize >= samples) {
        return Err(format!("{field} names sample {bad}, outside 0..{samples}"));
    }
    let mut seen = plates.to_vec();
    seen.sort_unstable();
    match seen.windows(2).find(|w| w[0] == w[1]) {
        Some(w) => Err(format!("{field} names sample {} twice", w[0])),
        None => Ok(()),
    }
}

fn minutes(field: &str, figures: Option<&[f64]>, samples: usize) -> Result<(), String> {
    let Some(figures) = figures else { return Ok(()) };
    if figures.len() != samples {
        return Err(format!("{field} gives {} figures for {samples} samples; give one per sample", figures.len()));
    }
    match figures.iter().find(|m| !(**m >= 0.0 && m.is_finite())) {
        Some(m) => Err(format!("{field} holds {m}, which must be 0 or more minutes")),
        None => Ok(()),
    }
}

/// Every job of one task shares its period: a task IS a rate, so two periods under one name is
/// two tasks under one name. Checked across the whole file, by file index.
pub(super) fn tasks(experiments: &[Protocol]) -> Result<(), String> {
    let mut first: std::collections::HashMap<&str, (usize, Option<f64>)> = std::collections::HashMap::new();
    for (i, p) in experiments.iter().enumerate() {
        let Some(task) = p.task.as_deref() else { continue };
        let (j, period) = *first.entry(task).or_insert((i, p.period));
        if period != p.period {
            return Err(format!(
                "experiments {j} and {i} are both task \"{task}\" but declare periods {} and {}; \
                 every job of one task must declare the same period",
                shown(period), shown(p.period)
            ));
        }
    }
    Ok(())
}

fn shown(period: Option<f64>) -> String {
    period.map_or_else(|| "none".to_string(), |t| t.to_string())
}

/// A distribution's mean is the step's declared minutes, and the distribution its spread.
pub(super) fn declare(s: Step) -> Result<DagStep, String> {
    let window = crate::paths::Window { name: s.name, release_at: s.release_at, expires: s.expires, due: s.due };
    let (duration, spread) = match s.duration {
        Timing::Fixed(m) => (m, None),
        Timing::Distribution(d) => (d.mean(), Some(d)),
    };
    Ok(DagStep {
        kind: kind_from_name(&s.kind)?, samples: s.samples, deps: s.deps, duration, spread,
        terminal: false, max_wait: s.max_wait, instrument_type: s.instrument_type, window,
    })
}
