//! "What lab do I need?" and "How much can my lab do?" (`simlab::sizing`), one row at a time, so the
//! analysis worker can show each as it lands and stop between two. Empty `lab_json` and
//! `experiments_json` mean none, as in `summarize`; a refusal is `{"error": "..."}`.

use simlab::parameters::Parameters;
use simlab::sizing::{bycell, grow, load, Goal, Stop, Week};
use wasm_bindgen::prelude::*;

use crate::lab::{error, manifest, params};

#[derive(serde::Serialize)]
struct Row<T> {
    goal: Goal,
    row: T,
}

/// A count measured, with the window its arrivals were drawn over ("a week", "in 14.0 days") and,
/// when the file has entries at a fixed minute, how they were scaled: both as the CLI says them.
#[derive(serde::Serialize)]
struct LoadRow {
    point: load::Point,
    of: usize,
    window: String,
    timed: Option<String>,
}

/// The lab with `counts_json` of each kind (`[]`: one of each), and what follows it. `until` is
/// where the list ends, as the CLI's `--until` says it: empty for when nothing was short, or
/// `on-time` for the first lab that meets every due time the work states.
#[wasm_bindgen]
pub fn lab_step(params_json: &str, lab_json: &str, experiments_json: &str, seed: u64, counts_json: &str, most: usize, until: &str) -> String {
    answer(params_json, lab_json, experiments_json, seed, |week| {
        let counts: Vec<usize> = serde_json::from_str(counts_json).map_err(|e| format!("counts: {e}"))?;
        let stop = if until.trim().is_empty() { Stop::NothingShort } else { Stop::parse(until)? };
        grow::step_until(week, &counts, most, stop)
    })
}

/// The lab on hand with `copies` of its zone `zone` (`--size-lab --kind ZONE`), and what follows it.
#[wasm_bindgen]
pub fn zone_step(params_json: &str, lab_json: &str, experiments_json: &str, seed: u64, zone: &str, copies: usize, most: usize) -> String {
    answer(params_json, lab_json, experiments_json, seed, |week| bycell::step(week, zone, copies, most))
}

/// The zones of a lab that can be grown by their copies, those its benches name, as a JSON list.
#[wasm_bindgen]
pub fn lab_zones(lab_json: &str) -> String {
    manifest(lab_json).map_or_else(|why| error(&why), |lab| serde_json::json!(bycell::zones(&lab)).to_string())
}

/// The lab on hand at the `index`th count, of `of`.
#[wasm_bindgen]
pub fn load_point(params_json: &str, lab_json: &str, experiments_json: &str, seed: u64, index: usize) -> String {
    answer(params_json, lab_json, experiments_json, seed, |week| {
        let multiple = load::MULTIPLES.get(index).ok_or("no such count")?;
        let point = load::point(week, *multiple)?;
        Ok(LoadRow { point, of: load::MULTIPLES.len(), window: load::window(week), timed: load::timed_note(week) })
    })
}

fn answer<T: serde::Serialize>(params_json: &str, lab: &str, experiments: &str, seed: u64, ask: impl Fn(&Week) -> Result<T, String>) -> String {
    let row = || -> Result<String, String> {
        let params: Parameters = params(params_json)?;
        let lab = if lab.trim().is_empty() { None } else { Some(manifest(lab)?) };
        let experiments = Some(experiments).filter(|t| !t.trim().is_empty());
        let week = Week { params: &params, experiments, lab: lab.as_ref(), seed };
        let row = Row { goal: week.goal(), row: ask(&week)? };
        serde_json::to_string(&row).map_err(|e| e.to_string())
    };
    row().unwrap_or_else(|why| error(&why))
}
