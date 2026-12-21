//! Tests for [`super`]. Offline by design, like `deploytests.rs`: the reading half is the
//! guest's (`net/bridge/src/cluster/archive.rs`) and needs a real cluster. What is new HERE is
//! the request shape and the id the rows are stored under — and the id is the part that fails
//! silently, because a wrong one returns zero rows rather than an error.

use super::*;

fn small() -> parameters::Parameters {
    parameters::Parameters { total_experiments: 4, ..Default::default() }
}

/// Params alone is a whole request: a tab holding a configuration can ask about its run
/// without assembling a verb it does not have.
#[test]
fn params_alone_is_a_valid_request_and_takes_the_clis_seed() {
    let body = format!(r#"{{"params":{}}}"#, serde_json::to_string(&small()).unwrap());
    let req: LogsRequest = serde_json::from_str(&body).expect("params is enough");
    assert_eq!(req.seed, 42, "the CLI's default seed");
}

/// The id the route echoes is the id the rows are under: policy AND seed, so two runs
/// differing only in scheduler do not read each other's logs back.
#[test]
fn the_workflow_named_is_policy_and_seed() {
    let params = parameters::Parameters { scheduler_type: "edf".to_string(), ..small() };
    let spec = fidelity::spec(&params, 7, DEFAULT_TIME_FACTOR, DEFAULT_TIME_BUDGET_SECS).unwrap();
    assert_eq!(fidelity::workflow(&spec), "simtile-edf-7");
    let other = fidelity::spec(&small(), 7, DEFAULT_TIME_FACTOR, DEFAULT_TIME_BUDGET_SECS).unwrap();
    assert_ne!(fidelity::workflow(&spec), fidelity::workflow(&other));
}

/// The id is spelled twice on purpose — here and in `net/bridge`'s `input::workflow`, which
/// does not link `simlab` — so the two spellings are pinned against each other rather than
/// trusted. A drift here is invisible at runtime: the query simply matches no rows and the
/// run reads as having logged nothing.
#[test]
fn the_guest_spells_the_workflow_id_the_same_way() {
    let guest = include_str!("../../net/bridge/src/input.rs");
    assert!(
        guest.contains(r#"format!("simtile-{}-{}", f.scheduler, f.seed)"#),
        "net/bridge's input::workflow no longer spells the id as scheduler-then-seed"
    );
}
