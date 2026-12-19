//! The web lab editor's three entries: run a declared lab, and carry one to and from TOML.
//!
//! The page holds its lab as a `lab_manifest::Manifest` in JSON — the same shape the TOML
//! has, field for field — so nothing here translates; it only crosses the boundary. TOML is
//! parsed and written by the crate alone, never by the page, so an exported file is exactly
//! what `simlab --lab` reads.
//!
//! These answer a refusal as `{"error": "..."}` rather than panicking as `simulate` does: an
//! editor makes impossible labs on the way to possible ones (delete the last storage
//! instrument, then add one back), and each of those has to read as a message, not a crash.

use simlab::{engine, labweek, parameters, scheduler};
use wasm_bindgen::prelude::*;

use crate::types::serialize;

/// Run the full simulation on a declared lab. Same output as `simulate`, whose `graph` now
/// carries each instrument's `name`, `processing` and the lab's bench names.
#[wasm_bindgen]
pub fn simulate_lab(params_json: &str, lab_json: &str, seed: u64) -> String {
    run(params_json, lab_json, seed).unwrap_or_else(|why| error(&why))
}

fn run(params_json: &str, lab_json: &str, seed: u64) -> Result<String, String> {
    let mut params = params(params_json)?;
    let lab = manifest(lab_json)?;
    let (g, events) = labweek::scenario(&lab, &mut params, seed)?;
    let sched = scheduler::try_from_name(&params.scheduler_type)?;
    Ok(serialize(&g, &engine::run(&g, &params, &events, seed, &*sched)))
}

/// The lab as a TOML file, in the hand-written style `labs/*.toml` uses.
#[wasm_bindgen]
pub fn lab_to_toml(lab_json: &str) -> String {
    manifest(lab_json).map(|m| lab_manifest::to_toml(&m)).unwrap_or_else(|why| error(&why))
}

/// A TOML file as the page's JSON lab, validated — or the parser's message, which carries
/// the line and column.
#[wasm_bindgen]
pub fn lab_from_toml(text: &str) -> String {
    match lab_manifest::parse(text) {
        Ok(m) => serde_json::to_string(&m).expect("a manifest serializes"),
        Err(e) => error(&e.to_string()),
    }
}

pub(crate) fn manifest(json: &str) -> Result<lab_manifest::Manifest, String> {
    let m = serde_json::from_str(json).map_err(|e| format!("lab: {e}"))?;
    lab_manifest::validate(&m).map_err(|e| e.to_string())?;
    Ok(m)
}

/// The page's params blob, or why it is not one. Never the defaults on a parse failure: one
/// fractional count (`bpa_num: 5.5` is not a usize) used to swap the WHOLE configuration for
/// the command line's, and the page then described that run as the person's lab.
pub(crate) fn params(json: &str) -> Result<parameters::Parameters, String> {
    serde_json::from_str(json).map_err(|e| format!("params: {e}"))
}

pub(crate) fn error(why: &str) -> String {
    serde_json::json!({ "error": why }).to_string()
}
