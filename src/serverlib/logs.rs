//! POST /api/logs: what a run's containers said, after the fact (S-107a).
//!
//! A read, and the only route that is useful with the fleet gone — `fidelity::logs::fetch`
//! reads the archive the bridge writes under `target/fleet/archive` at teardown, which
//! outlives the fleet. So this is not a fifth deploy verb: it changes nothing, it is not
//! in `deploy::VERBS`, and it must not be reachable as one.
//!
//! `workflow` is echoed back because the browser cannot compute it. The id is
//! `simtile-<scheduler>-<seed>`, spelled in the host (`fidelity::workflow`) and again in the
//! guest (`net/bridge`'s `input::workflow`); a third copy in TypeScript is the one that would
//! drift silently, since a wrong id reads as "this run logged nothing".
//!
//! No verb, no params beyond the facility: the request says WHICH run, and scheduler + seed
//! is all that takes.

use rocket::response::status::Custom;
use rocket::serde::json::Json;
use serde::Serialize;

use crate::protocol::{DEFAULT_TIME_BUDGET_SECS, DEFAULT_TIME_FACTOR};
use crate::{fidelity, parameters};

/// The run's archived lines, oldest first, beside the id they were stored under.
#[derive(Debug, Serialize)]
#[serde(crate = "rocket::serde")]
pub struct LogsOutput {
    pub workflow: String,
    pub lines: Vec<fidelity::logs::LogLine>,
}

/// Same params blob and seed as the other two routes, so a tab that already holds a
/// configuration can ask about it without assembling a different shape.
#[derive(rocket::serde::Deserialize)]
#[serde(crate = "rocket::serde")]
pub struct LogsRequest {
    pub params: parameters::Parameters,
    #[serde(default = "default_seed")]
    pub seed: u64,
}

fn default_seed() -> u64 {
    42
}

/// The archived lines for the facility described. No demand is generated: the workflow id
/// is `scheduler` + `seed`, and arrivals have nothing to do with which rows come back.
pub fn run(req: &LogsRequest) -> Result<LogsOutput, String> {
    let spec = fidelity::spec(&req.params, req.seed, DEFAULT_TIME_FACTOR, DEFAULT_TIME_BUDGET_SECS)?;
    Ok(LogsOutput {
        workflow: fidelity::workflow(&spec),
        lines: fidelity::logs::fetch(&spec)?,
    })
}

/// A refusal answers 500 with the reason. An EMPTY answer is a 200: a run that logged
/// nothing and a fleet that was never built are different facts, and the first one is not an
/// error — the second arrives as the guest's "nothing has been built".
pub fn logs_impl(req: Json<LogsRequest>) -> Result<Json<LogsOutput>, Custom<String>> {
    match run(&req) {
        Ok(out) => Ok(Json(out)),
        Err(why) => Err(Custom(rocket::http::Status::InternalServerError, why)),
    }
}

#[cfg(test)]
#[path = "logstests.rs"]
mod tests;
