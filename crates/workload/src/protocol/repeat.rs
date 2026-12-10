//! `repeat` (issue #24): an experiment's steps again and again, `every` minutes apart. A plate
//! that stays in storage for 10 days, read once a day and topped up every fifth day, is one
//! experiment of a five-day pattern repeated twice, not 12 experiments that forget it is one
//! plate.
//!
//! Copy k of the steps (from 0) is the steps with their deps moved by k times the pattern's
//! length and each release moved `k * every` later; a step of a later copy that declares no
//! `release_at` is released at the start of its copy (`k * every`), so copy k never starts
//! before its time just because copy k - 1 is done. Copies are NOT chained by deps: each plate
//! meets its steps in index order anyway (`engine/core/progress.rs`), so copy k waits for the
//! plate's part of copy k - 1, and a step of copy k - 1 that expired (`expires`) does not hold
//! up copy k.

use super::Step;

/// The pattern's repetition: `times` copies in all (1 = the steps once), `every` minutes apart.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repeat {
    pub every: f64,
    pub times: usize,
}

// The most steps one experiment may hold once repeated (a step index is a `u16`, and the plan
// adds a measurement): the parameters' own ceiling on `steps_max`.
use crate::parameters::MOST_STEPS;

/// `steps`, repeated as `repeat` says; unchanged without one.
pub(super) fn expand(steps: Vec<Step>, repeat: Option<Repeat>) -> Result<Vec<Step>, String> {
    let Some(Repeat { every, times }) = repeat else { return Ok(steps) };
    if !(every > 0.0 && every.is_finite()) || times == 0 {
        return Err(format!("repeat needs every > 0 minutes and times >= 1, not every {every}, times {times}"));
    }
    // Checked: an unchecked product wraps in a release build and slips under the ceiling.
    match steps.len().checked_mul(times) {
        Some(n) if n <= MOST_STEPS => {}
        n => return Err(format!("repeat makes {} steps; one experiment holds at most {MOST_STEPS}", n.map_or("too many".into(), |n| n.to_string()))),
    }
    Ok((0..times).flat_map(|k| copy(&steps, k, every)).collect())
}

/// Copy `k` of `steps`.
fn copy(steps: &[Step], k: usize, every: f64) -> Vec<Step> {
    let shift = k * steps.len();
    let later = k as f64 * every;
    let moved = |s: &Step| Step {
        deps: s.deps.iter().map(|d| d + shift).collect(),
        release_at: if k == 0 { s.release_at } else { Some(s.release_at.unwrap_or(0.0) + later) },
        ..s.clone()
    };
    steps.iter().map(moved).collect()
}
