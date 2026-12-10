//! "What lab do I need?": start with one instrument of every kind the experiments ask for, and add
//! one at a time to the busiest kind the week was short of (`shortage.rs`), measuring every lab on
//! the way. It ends when the week was short of nothing (another instrument would have had nothing
//! to take), or at the most instruments the person allows, and says which.

use super::needs::{kinds, lab_of, Kind};
use super::shortage::short;
use super::{Figures, Stop, Week};
use crate::engine::Results;
use lab_manifest::Manifest;

/// The most instruments, when the person does not say.
pub const DEFAULT_MOST: usize = 100;

/// One kind's part in a lab.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Held {
    pub name: String,
    pub instruments: usize,
    pub busy_pct: f64,
}

/// One lab measured. `next` is the kind the next lab has one more of; `None` when
/// the week was short of nothing.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Rung {
    pub instruments: usize,
    pub kinds: Vec<Held>,
    pub figures: Figures,
    pub next: Option<usize>,
    pub lab: Manifest,
}

/// Why the list ends where it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ended {
    NothingShort,
    Limit,
    /// Every stated window met the share asked (`--until`, `until.rs`).
    OnTime,
}

/// The lab of `counts[k]` of each kind, measured; no counts is one of each.
pub fn rung(week: &Week, counts: &[usize]) -> Result<Rung, String> {
    let kinds = kinds(week)?;
    let one = vec![1; kinds.len()];
    let counts = if counts.is_empty() { &one } else { counts };
    if counts.len() != kinds.len() || counts.contains(&0) {
        return Err(format!("the experiments ask for {} kinds of instrument, at least one of each, not {counts:?}", kinds.len()));
    }
    let lab = lab_of(&kinds, counts, week);
    let (graph, results) = week.run(Some(&lab))?;
    let held: Vec<Held> = kinds.iter().zip(counts).map(|(k, &n)| Held { name: k.name().into(), instruments: n, busy_pct: busy(k, &results) }).collect();
    let next = busiest(&held, &short(&kinds, &graph, &results));
    Ok(Rung { instruments: counts.iter().sum(), kinds: held, figures: Figures::of(&results), next, lab })
}

/// One lab, and what follows it: the next one's counts, or why it is the last.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Step {
    pub rung: Rung,
    pub next: Option<Vec<usize>>,
    pub ended: Option<Ended>,
}

/// The lab of `counts` (none: one of each), in a list of at most `most` instruments. A caller that
/// wants to be heard between labs (the page's worker) asks for one at a time; [`grow`] asks for all.
pub fn step(week: &Week, counts: &[usize], most: usize) -> Result<Step, String> {
    step_until(week, counts, most, Stop::NothingShort)
}

/// [`step`], ending where `stop` says (`until.rs`).
pub fn step_until(week: &Week, counts: &[usize], most: usize, stop: Stop) -> Result<Step, String> {
    let least = kinds(week)?.len();
    if least > most {
        return Err(format!("the experiments need {least} instruments, one of each kind; the most allowed is {most}"));
    }
    let rung = rung(week, counts)?;
    let ended = ended(&rung, most, stop)?;
    let next = rung.next.filter(|_| ended.is_none()).map(|k| one_more(&rung, k));
    Ok(Step { rung, next, ended })
}

/// Why `rung` is the last, if it is: the stop met, nothing short, or the limit reached.
pub(super) fn ended(rung: &Rung, most: usize, stop: Stop) -> Result<Option<Ended>, String> {
    if stop.met(&rung.figures)? {
        return Ok(Some(Ended::OnTime));
    }
    Ok(match rung.next {
        None => Some(Ended::NothingShort),
        Some(_) if rung.instruments >= most => Some(Ended::Limit),
        Some(_) => None,
    })
}

fn one_more(r: &Rung, kind: usize) -> Vec<usize> {
    r.kinds.iter().enumerate().map(|(k, h)| h.instruments + usize::from(k == kind)).collect()
}

/// Every lab from one of each up to `most` instruments, each handed to `seen` as it is measured.
pub fn grow(week: &Week, most: usize, seen: impl FnMut(Rung)) -> Result<Ended, String> {
    grow_until(week, most, Stop::NothingShort, seen)
}

/// [`grow`], ending where `stop` says.
pub fn grow_until(week: &Week, most: usize, stop: Stop, mut seen: impl FnMut(Rung)) -> Result<Ended, String> {
    let mut counts = Vec::new();
    loop {
        let s = step_until(week, &counts, most, stop)?;
        seen(s.rung);
        if let Some(ended) = s.ended {
            return Ok(ended);
        }
        counts = s.next.unwrap_or_default();
    }
}

pub(super) fn busy(k: &Kind, r: &Results) -> f64 {
    let class = k.class.display_name();
    let typed = r.type_use.iter().find(|t| t.class == class && t.instrument_type == k.instrument_type).map(|t| t.busy_pct);
    typed.or_else(|| r.class_use.iter().find(|c| c.class == class).map(|c| c.busy_pct)).unwrap_or(0.0)
}

/// The busiest kind the run was short of; ties go to the first.
fn busiest(held: &[Held], short: &[bool]) -> Option<usize> {
    let wanted = (0..held.len()).filter(|&k| short[k]);
    wanted.reduce(|best, k| if held[k].busy_pct > held[best].busy_pct { k } else { best })
}
