//! Tests for [`super`]. Every arm here is offline BY DESIGN: the docker half of this route
//! is the same `fidelity::deploy::perform` the CLI drives, pinned live by
//! `tests/deploylifecycle.rs`. What is new at this boundary — and what these test — is the
//! request shape, the defaults, and the two refusals that must happen before the bridge is
//! ever spawned.

use super::*;

fn small() -> parameters::Parameters {
    parameters::Parameters { total_experiments: 4, ..Default::default() }
}

fn asking(verb: &str) -> DeployRequest {
    DeployRequest {
        params: small(),
        seed: 42,
        verb: verb.to_string(),
        time_factor: DEFAULT_TIME_FACTOR,
        time_budget_secs: DEFAULT_TIME_BUDGET_SECS,
    }
}

/// A mistyped verb must be refused by NAME, and refused before anything is spawned: `up`
/// and `down` are opposites, so a fallback to either would destroy a running fleet or
/// silently not act. The error naming no bridge is the proof nothing was staged.
#[test]
fn an_unknown_verb_is_refused_by_name_and_nothing_is_spawned() {
    let e = run(&asking("uup")).map(|_| ()).expect_err("'uup' must not resolve");
    assert!(e.contains("uup"), "{e}");
    for verb in fidelity::deploy::VERBS {
        assert!(e.contains(verb), "the error must list '{verb}': {e}");
    }
    assert!(!e.contains("netbridge"), "the bridge was reached before the verb was checked: {e}");
}

/// And the S-104a guard is inherited rather than restated: a typo'd policy is refused where
/// the deployment is resolved, so it cannot reach `from_name`'s silent fallback by
/// arriving over HTTP instead of over argv.
#[test]
fn an_unknown_policy_is_refused_before_any_fleet_is_staged() {
    let params = parameters::Parameters { scheduler_type: "gredy".to_string(), ..small() };
    let asked = DeployRequest { params, ..asking("build") };
    let e = run(&asked).map(|_| ()).expect_err("'gredy' must not resolve");
    assert!(e.contains("gredy"), "{e}");
    assert!(!e.contains("netbridge"), "a fleet was staged under a policy that does not exist: {e}");
}

/// S-166, and the same shape as the policy guard above: a facility no bench can hold is
/// refused before a fleet is staged for a lab that cannot exist.
#[test]
fn a_facility_no_bench_can_hold_is_refused_before_any_fleet_is_staged() {
    let params = parameters::Parameters { bpa_num: 5, ipb_num: 4, ..small() };
    let asked = DeployRequest { params, ..asking("up") };
    let e = run(&asked).map(|_| ()).expect_err("4 slots cannot hold 5 types");
    assert!(e.contains("ipb_num = 4"), "the error must name the parameter to raise: {e}");
    assert!(!e.contains("netbridge"), "a fleet was staged for a lab that cannot exist: {e}");
}

/// Every verb the route advertises is a verb it accepts. The refusal above is only
/// meaningful if the four real names get past it.
#[test]
fn every_advertised_verb_parses() {
    for verb in fidelity::deploy::VERBS {
        let parsed = fidelity::deploy::parse(verb).unwrap_or_else(|e| panic!("'{verb}': {e}"));
        assert_eq!(parsed.name(), verb);
    }
}

/// The body a tab can actually send: params and a verb, nothing else. The seed and both
/// clocks default to the CLI's own values, so a request that omits them asks for the run
/// the terminal would have made — not for `time_factor: 0`, which is refused downstream.
#[test]
fn a_request_carrying_only_params_and_a_verb_takes_the_clis_defaults() {
    let body = format!(r#"{{"params":{},"verb":"status"}}"#, serde_json::to_string(&small()).unwrap());
    let req: DeployRequest = serde_json::from_str(&body).expect("params + verb is enough");
    assert_eq!(req.seed, 42, "the CLI's default seed");
    assert_eq!(req.time_factor, DEFAULT_TIME_FACTOR);
    assert_eq!(req.time_budget_secs, DEFAULT_TIME_BUDGET_SECS);
}

/// The clocks are the caller's when the caller states them: `--time-factor` is the flag that
/// decides how long a `cloud` run takes in real seconds, and a route that pinned it to the
/// default would make the tab's own control inert (the S-100 defect class).
#[test]
fn the_clocks_the_request_states_are_the_ones_that_travel() {
    let asked = DeployRequest { time_factor: 20.0, time_budget_secs: 90, ..asking("up") };
    let spec = fidelity::spec(&asked.params, asked.seed, asked.time_factor, asked.time_budget_secs).unwrap();
    assert_eq!((spec.time_factor, spec.time_budget_secs), (20.0, 90));
}
