//! The two dispatch arms that address the container fleet instead of running a simulation
//! here: `--deploy <verb>` and `--detach`.
//!
//! Split out of `dispatch.rs` at S-101b, which was at 248 of the 250-line limit. The move of
//! [`dispatch_deploy`] is behaviour-preserving — same body, same ordering ahead of
//! `warn_inert_clocks` — and [`dispatch_detach`] is what is new.
//!
//! They belong together because they share the one property that makes them come first in
//! `dispatch_command`: both always address the fleet, so `--time-factor` and `--fail-rate` are
//! live whatever `--fidelity` says, and warning them inert would be wrong.

use super::*;
use crate::simulate::build_scenario;
use simlab::fidelity::{self, Fidelity, deploy};

/// Checked before `warn_inert_clocks` (S-105b): a deploy verb always addresses the fleet, so
/// `--time-factor` is live whatever `--fidelity` says, and warning it inert would be wrong. It
/// runs no simulation, which is why it does not go through `dispatch_fidelity`.
pub(crate) fn dispatch_deploy(params: &parameters::Parameters, cli: &Cli, verb: deploy::Verb) {
    let (_, events) = build_scenario(params, cli);
    let spec = fidelity::spec(params, cli.seed, cli.time_factor(), cli.time_budget_secs());
    match spec.and_then(|spec| deploy::run(verb, &events, &spec)) {
        Ok(line) => println!("{line}"),
        Err(e) => { eprintln!("Error: {e}"); std::process::exit(1); }
    }
}

/// Hand the run to a container and return (S-101b). Ahead of the deploy arm in
/// `dispatch_command` so `--deploy up --detach` reaches [`detach_misuse`] and is refused,
/// rather than doing the deploy and dropping the flag in silence.
pub(crate) fn dispatch_detach(params: &parameters::Parameters, cli: &Cli) {
    if let Some(why) = detach_misuse(cli) {
        eprintln!("Error: {why}");
        std::process::exit(1);
    }
    crate::params::refuse_unorderable_week(params, cli);
    let (_, events) = build_scenario(params, cli);
    let spec = fidelity::spec(params, cli.seed, cli.time_factor(), cli.time_budget_secs());
    match spec.and_then(|spec| fidelity::host::detach(params, &events, &spec)) {
        Ok(line) => println!("{line}"),
        Err(e) => { eprintln!("Error: {e}"); std::process::exit(1); }
    }
}

/// Why this `--detach` cannot be honored, or `None`. Returns the reason rather than exiting so
/// it is testable, the same shape as `dispatch::is_multi_run_mode`.
pub(crate) fn detach_misuse(cli: &Cli) -> Option<&'static str> {
    if cli.fidelity != Fidelity::Cloud {
        return Some(NOT_CLOUD);
    }
    if cli.deploy.is_some() {
        return Some(NOT_A_DEPLOY_VERB);
    }
    match crate::dispatch::is_multi_run_mode(cli) {
        true => Some(NOT_MULTI_RUN),
        false => None,
    }
}

/// A local run is in THIS process by definition, so there is nothing to detach from it.
/// Refused rather than ignored: silently running in the foreground is the failure the flag
/// exists to prevent, and it only shows up hours later when the terminal closes.
const NOT_CLOUD: &str = "--detach runs in a container against a deployed fleet, so it needs \
     --fidelity cloud; a local run is already in this process";

/// The four verbs drive the fleet's lifecycle and are mirrored in the web UI; detaching starts
/// a simulation, which is deliberately not one of them. Combining them is a request to deploy
/// and to run in one command, and the fleet has to be healthy before the run can start.
const NOT_A_DEPLOY_VERB: &str = "--detach is not a deploy verb: bring the fleet up first with \
     --deploy up, then run --detach against it";

/// Same reason `reject_multi_run_modes` refuses them for `--fidelity cloud` at all: one
/// container runs one simulation, so a detached sweep would silently be a detached single run.
const NOT_MULTI_RUN: &str = "--detach runs one simulation; it cannot be combined with \
     --bench/--compare/--sweep/--curves/--montecarlo/--sensitivity/--interactive";

#[cfg(test)]
#[path = "fleettests.rs"]
mod tests;
