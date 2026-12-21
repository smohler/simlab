//! POST /api/simulate: run the full engine and return the same `{graph, results}`
//! JSON the WASM `simulate` export produces, so the web layer parses one shape
//! whether it computes in-browser or on the server. Moved here (behavior-preserving)
//! to keep `bin/server.rs` to route definitions only.
//!
//! Since S-53 the request also carries a **fidelity**, because the browser is the
//! only place a `cloud` run can be asked for without a terminal: WASM has no fleet to
//! address, so a `cloud` run is always this route. The response then carries the fleet
//! report beside the metrics — a container count is not something `Results` can hold,
//! `Results` describes the modelled facility.

use super::limits::{self, Unanswered};
use rocket::http::Status;
use rocket::serde::json::Json;
use serde::Serialize;
use crate::protocol::{DEFAULT_TIME_BUDGET_SECS, DEFAULT_TIME_FACTOR};
use crate::{demand, fidelity, graph, labweek, parameters};

/// The web-facing payload: facility graph + run metrics/outcomes, plus the fleet
/// report when a fleet was brought up. `fleet` is omitted rather than null for a
/// `local` run, so the existing WASM-shaped consumers see the shape they always saw.
#[derive(Debug, Serialize)]
#[serde(crate = "rocket::serde")]
pub struct SimOutput {
    pub graph: graph::Graph,
    pub results: crate::engine::Results,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fleet: Option<fidelity::Record>,
}

/// Run one simulation from a full `Parameters` blob, a seed and a fidelity name. An
/// unknown fidelity is refused by name (`fidelity::parse`), never quietly run locally:
/// a `cloud` request answered in-process would report a fleet-less run as a fleet's.
///
/// Two things the CLI has always said and this route dropped are said here too (S-171), each
/// from the ONE function that formats it, so the two front ends cannot report one run
/// differently. The inputs note (`Results.inputs`, rebuild slice 3): what the run supplied for
/// the rule, or stood in for, is the same fact whichever front end asked; the page also reads it
/// off `results`. And `Run::notes`: the caveats and the mechanism's facts — a clamp, a poll
/// floor, the fleet's share — which `SimOutput` has no field for. Both are also the lines a
/// LOCAL run has to offer the journal.
pub fn run(
    params: &parameters::Parameters,
    seed: u64,
    fidelity_name: &str,
) -> Result<SimOutput, String> {
    params.validate()?;
    known_rule(params)?;
    crate::labweek::check_layout(params)?;
    crate::scheduler::inputs::check_week(&params.scheduler_type, params)?;
    fidelity::parse(fidelity_name)?;
    across(params, &demand::generate(params, seed), seed, fidelity_name)
}

/// `events` at the asked-for fidelity, on the random layout `fidelity::run` builds.
fn across(
    params: &parameters::Parameters,
    events: &[demand::DemandEvent],
    seed: u64,
    fidelity_name: &str,
) -> Result<SimOutput, String> {
    let which = fidelity::parse(fidelity_name)?;
    let spec = fidelity::spec(params, seed, DEFAULT_TIME_FACTOR, DEFAULT_TIME_BUDGET_SECS)?;
    let run = fidelity::run(params, events, which, &spec)?;
    crate::scheduler::inputs::announce(&run.results.inputs);
    run.notes(DEFAULT_TIME_BUDGET_SECS).into_iter().for_each(crate::journal::say);
    Ok(SimOutput { graph: graph::Graph::build(params), results: run.results, fleet: run.fleet })
}

/// `run` on a DECLARED lab — the web editor's manifest — through the same
/// `labweek::scenario` WASM's `simulate_lab` uses, so the two web routes run one lab
/// one way. Local only, as `--lab` is on the CLI: device identity in a fleet is bench-major
/// on one `ipb_num`, which benches of unequal size do not have.
pub fn run_lab(
    params: &parameters::Parameters,
    lab: &lab_manifest::Manifest,
    seed: u64,
    fidelity_name: &str,
) -> Result<SimOutput, String> {
    local_only(fidelity_name)?;
    known_rule(params)?;
    let mut params = params.clone();
    let (graph, events) = labweek::scenario(lab, &mut params, seed)?;
    Ok(in_process(graph, &params, &events, seed))
}

/// The rule the parameters name, refused by name when this build has none such (a typo, or CP-SAT
/// on a server built without it): `from_name` would run fcfs under its label.
fn known_rule(params: &parameters::Parameters) -> Result<(), String> {
    crate::scheduler::try_from_name(&params.scheduler_type).map(|_| ())
}

const LAB_IS_LOCAL: &str = "a declared lab runs locally for now; cloud runs need the random layout";

fn local_only(fidelity_name: &str) -> Result<(), String> {
    if fidelity::parse(fidelity_name)? == fidelity::Fidelity::Local { Ok(()) } else { Err(LAB_IS_LOCAL.into()) }
}

/// The engine, here, on a graph the caller built — a declared lab's, which `fidelity::run`
/// (it builds the random layout from the parameters) cannot be handed.
fn in_process(graph: graph::Graph, params: &parameters::Parameters, events: &[demand::DemandEvent], seed: u64) -> SimOutput {
    let sched = crate::scheduler::from_name(&params.scheduler_type); // checked by `known_rule`
    let results = crate::engine::run(&graph, params, events, seed, &*sched);
    crate::scheduler::inputs::announce(&results.inputs);
    SimOutput { graph, results, fleet: None }
}

/// A submitted experiment file (`--experiments`) as the demand, through the same
/// `protocol::scenario` WASM's `simulate_experiments` uses. On the random layout it runs at
/// any fidelity, like `run`; on a declared lab, locally only, like `run_lab`.
pub fn run_file(
    params: &parameters::Parameters,
    text: &str,
    lab: Option<&lab_manifest::Manifest>,
    seed: u64,
    fidelity_name: &str,
) -> Result<SimOutput, String> {
    if lab.is_some() {
        local_only(fidelity_name)?;
    }
    known_rule(params)?;
    let mut params = params.clone();
    let (graph, events) = crate::protocol::scenario(&mut params, text, lab, seed)?;
    match lab {
        Some(_) => Ok(in_process(graph, &params, &events, seed)),
        None => across(&params, &events, seed, fidelity_name).map(|out| SimOutput { graph, ..out }),
    }
}

/// Request body: the parameters, plus an optional seed (defaults to 42, the CLI default)
/// and an optional fidelity (defaults to `local`, so an older client is unchanged). `lab`,
/// when present, is a declared lab that replaces the parameters' random layout.
#[derive(rocket::serde::Deserialize)]
#[serde(crate = "rocket::serde")]
pub struct SimRequest {
    pub params: parameters::Parameters,
    #[serde(default = "default_seed")]
    pub seed: u64,
    #[serde(default = "default_fidelity")]
    pub fidelity: String,
    #[serde(default)]
    pub lab: Option<lab_manifest::Manifest>,
    /// A submitted experiment file, as the JSON it is (`{"experiments": [...]}`), which then
    /// IS the demand. A JSON value rather than the typed `Submission` so a malformed one is
    /// refused with `protocol`'s own message, not Rocket's bare 422.
    #[serde(default)]
    pub experiments: Option<rocket::serde::json::Value>,
}

fn default_seed() -> u64 {
    42
}

fn default_fidelity() -> String {
    fidelity::NAMES[0].to_string()
}

/// Route handler body, kept out of `bin/server.rs`. A failed run answers 500 with the
/// reason — a `cloud` run that found no bridge, or a fleet that never became healthy,
/// is a fact the panel has to be able to show.
///
/// The run happens on its OWN OS thread, off Rocket's runtime (S-129). Rocket calls a
/// non-async handler on a tokio worker, and `transport::Cloud` talks to the fleet with
/// `reqwest::blocking` — which from inside a runtime stalls every request to the blocking
/// client's 30 s default timeout. Measured: the same fleet, the same spec, the same seed
/// answered a CLI run 4 times out of 4 and failed 3 out of 3 through this route with
/// "error sending request ... <- operation timed out" at the fourth operation, and moving
/// the call to a plain thread fixed it. A `spawn_blocking` would also leave the runtime,
/// but this file is the only sync boundary and does not otherwise know it is in one.
pub fn simulate_impl(
    req: Json<SimRequest>,
) -> Result<Json<SimOutput>, rocket::response::status::Custom<String>> {
    off_runtime(req.into_inner()).map(Json).map_err(|(status, why)| rocket::response::status::Custom(status, why))
}

/// `run` on a thread of its own, under the server's ceiling on runs at once and, for a local
/// run, its wall-clock limit (issue #62). A run refused or not answered in time is a 503; a run
/// that fails or panics, a 500.
fn off_runtime(req: SimRequest) -> Result<SimOutput, (Status, String)> {
    let busy = || (Status::ServiceUnavailable, format!("{} runs are already in progress (one whose answer timed out still runs until it finishes); try again when one finishes", limits::MOST_RUNS));
    let permit = limits::permit().ok_or_else(busy)?;
    let limit = (req.fidelity == "local").then_some(limits::LOCAL_RUN_LIMIT);
    let answer = limits::on_thread(limit, move || {
        let _held = permit; // given back when the run ends, answered or not
        dispatch(&req)
    });
    match answer {
        Ok(run) => run.map_err(|why| (Status::InternalServerError, why)),
        Err(Unanswered::TimedOut(t)) => Err((Status::ServiceUnavailable, format!("the run took more than {} s; ask for a smaller one (it still runs, and holds one of the {} places, until it finishes)", t.as_secs(), limits::MOST_RUNS))),
        Err(Unanswered::Panicked) => Err((Status::InternalServerError, "the simulation thread panicked; see the server log".into())),
    }
}

fn dispatch(req: &SimRequest) -> Result<SimOutput, String> {
    let SimRequest { params, seed, fidelity, lab, experiments } = req;
    match (experiments, lab) {
        (Some(file), lab) => run_file(params, &file.to_string(), lab.as_ref(), *seed, fidelity),
        (None, Some(lab)) => run_lab(params, lab, *seed, fidelity),
        (None, None) => run(params, *seed, fidelity),
    }
}

#[cfg(test)]
#[path = "simulatetests.rs"]
mod tests;
