mod lab;
mod sizing;
mod summary;
mod types;
mod work;

pub use lab::{lab_from_toml, lab_to_toml, simulate_lab};
pub use work::{describe_experiments, sample_dags, simulate_experiments, week_file};
pub use sizing::{lab_step, lab_zones, load_point, zone_step};
pub use summary::summarize;
use simlab::{demand, engine, graph, labweek, parameters, scheduler};
use types::serialize;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}

/// A config the CLI refuses must not quietly become a lab missing a whole instrument type
/// (S-166). There is no error channel back through these entries — `layouttab.ts` says so and
/// leans on the browser's own `min` guards — so this is the panic `Graph::build` already gives
/// an impossible facility, printed to the console by `console_error_panic_hook`.
fn refuse_impossible(params: &parameters::Parameters) {
    if let Err(why) = params.validate() {
        panic!("{why}");
    }
}

/// Run the full simulation and return JSON for the web layer.
#[wasm_bindgen]
pub fn simulate(params_json: &str, seed: u64) -> String {
    let params = match lab::params(params_json) {
        Ok(p) => p,
        Err(why) => return lab::error(&why),
    };
    refuse_impossible(&params);
    if let Err(why) = labweek::check_layout(&params) {
        return lab::error(&why);
    }
    if let Err(why) = scheduler::inputs::check_week(&params.scheduler_type, &params) {
        return lab::error(&why);
    }
    // A rule this build lacks (CP-SAT has no wasm build) is refused by name, never run as fcfs.
    let sched = match scheduler::try_from_name(&params.scheduler_type) {
        Ok(s) => s,
        Err(why) => return lab::error(&why),
    };
    let g = graph::Graph::build(&params);
    let events = demand::generate(&params, seed);
    let results = engine::run(&g, &params, &events, seed, &*sched);
    serialize(&g, &results)
}

#[cfg(test)]
mod tests;
