//! "What lab do I need?" and "How much can my lab do?" (`simlab::sizing`), one row at a time, so the
//! analysis worker can show each as it lands and stop between two. Empty `lab_json` and
//! `experiments_json` mean none, as in `summarize`; a refusal is `{"error": "..."}`.

use simlab::parameters::Parameters;
use simlab::sizing::{grow, load, Goal, Week};
use wasm_bindgen::prelude::*;

use crate::lab::{error, manifest, params};

#[derive(serde::Serialize)]
struct Row<T> {
    goal: Goal,
    row: T,
}

#[derive(serde::Serialize)]
struct LoadRow {
    point: load::Point,
    of: usize,
}

/// The lab with `counts_json` of each kind (`[]`: one of each), and what follows it.
#[wasm_bindgen]
pub fn lab_step(params_json: &str, lab_json: &str, experiments_json: &str, seed: u64, counts_json: &str, most: usize) -> String {
    answer(params_json, lab_json, experiments_json, seed, |week| {
        let counts: Vec<usize> = serde_json::from_str(counts_json).map_err(|e| format!("counts: {e}"))?;
        grow::step(week, &counts, most)
    })
}

/// The lab on hand at the `index`th count, of `of`.
#[wasm_bindgen]
pub fn load_point(params_json: &str, lab_json: &str, experiments_json: &str, seed: u64, index: usize) -> String {
    answer(params_json, lab_json, experiments_json, seed, |week| {
        let multiple = load::MULTIPLES.get(index).ok_or("no such count")?;
        Ok(LoadRow { point: load::point(week, *multiple)?, of: load::MULTIPLES.len() })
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
