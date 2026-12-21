//! POST /api/deploy: the fleet's lifecycle over HTTP (S-106a).
//!
//! The four verbs (`fidelity::deploy::VERBS`) were reachable from the CLI only, so a
//! browser could ask for a `cloud` RUN — one atomic bring-up, run, teardown — but never
//! for a deployment that outlives the request. That is the whole shape S-106b's tab needs:
//! configure, build, up, run, down, with something still running in between.
//!
//! The response carries the guest's `Record` beside the message on purpose. The tab has to
//! show a container COUNT, and recovering it by parsing "Fleet: 8 device containers up"
//! would put a parser — business logic — in the presentation layer.
//!
//! Note what this route deliberately does NOT do: bring a fleet down when the request ends.
//! `deploy::perform` constructs no drop guard, `up` leaves the fleet running, and the caller
//! owes a `down`. A route that tidied up after itself could not deploy anything.

use rocket::serde::json::Json;
use rocket::response::status::Custom;
use serde::Serialize;
use crate::protocol::{DEFAULT_TIME_BUDGET_SECS, DEFAULT_TIME_FACTOR};
use crate::{demand, fidelity, parameters};

/// The verb's own answer: the line the CLI would print, plus the two fleet facts the host
/// cannot compute for itself (`containers_up` is COUNTED by the guest from
/// its Ready device pods, never from `bpa_num x ipb_num`).
#[derive(Debug, Serialize)]
#[serde(crate = "rocket::serde")]
pub struct DeployOutput {
    pub verb: String,
    pub message: String,
    pub containers_up: usize,
    pub startup_secs: f64,
}

/// Request body: the same params blob `/api/simulate` takes, a seed, and one verb. The two
/// clocks default exactly as the CLI's do, so a tab that sends neither gets the CLI's run.
#[derive(rocket::serde::Deserialize)]
#[serde(crate = "rocket::serde")]
pub struct DeployRequest {
    pub params: parameters::Parameters,
    #[serde(default = "default_seed")]
    pub seed: u64,
    pub verb: String,
    #[serde(default = "default_factor")]
    pub time_factor: f64,
    #[serde(default = "default_budget")]
    pub time_budget_secs: u64,
}

fn default_seed() -> u64 {
    42
}

fn default_factor() -> f64 {
    DEFAULT_TIME_FACTOR
}

fn default_budget() -> u64 {
    DEFAULT_TIME_BUDGET_SECS
}

/// One verb against one facility. The demand is generated here because `build` and `up`
/// stage `demand.json` for the fleet they create — the verbs are not parameterless, they
/// deploy a specific lab.
pub fn run(req: &DeployRequest) -> Result<DeployOutput, String> {
    req.params.validate()?;
    crate::labweek::check_layout(&req.params)?;
    let which = fidelity::deploy::parse(&req.verb)?;
    let events = demand::generate(&req.params, req.seed);
    let spec = fidelity::spec(&req.params, req.seed, req.time_factor, req.time_budget_secs)?;
    let (record, message) = fidelity::deploy::perform(which, &events, &spec)?;
    Ok(DeployOutput {
        verb: which.name().to_string(),
        message,
        containers_up: record.containers_up,
        startup_secs: record.startup_secs,
    })
}

/// Route handler body, kept out of `bin/server.rs`. A refusal answers 500 with the reason:
/// an unknown verb, a missing `netbridge`, a fleet that never became healthy and a mistyped
/// scheduler are all facts the tab has to be able to show, and none of them is a 200.
pub fn deploy_impl(req: Json<DeployRequest>) -> Result<Json<DeployOutput>, Custom<String>> {
    match run(&req) {
        Ok(out) => Ok(Json(out)),
        Err(why) => Err(Custom(rocket::http::Status::InternalServerError, why)),
    }
}

#[cfg(test)]
#[path = "deploytests.rs"]
mod tests;
