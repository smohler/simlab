//! Tests for [`super`]. The load-bearing claim is that the synthesized chain is the
//! host's own default shape — `retrieve -> steps -> measure -> return`, depth `steps + 3` —
//! and that the two staged forms are told apart
//! by their JSON shape rather than by a flag.

use super::*;

/// A `DemandEvent` as an older host serialized it, extra fields and all: the streams
/// (`tickets`, `period`) arrive as nulls, and the retired `step_weight` and `service_time`
/// fields (both gone from the host) still arrive from an older one: a mirror that rejected
/// unknown fields would fail on a real run.
const STAGED: &str = r#"[
    {"time":12.5,"experiment_id":0,"samples":1,"steps":1,"priority":2,"deadline":72.5,
     "step_weight":null,"period":null,"tickets":null,"service_time":null},
    {"time":40.0,"experiment_id":1,"samples":1,"steps":1,"priority":0,"deadline":null,
     "step_weight":null,"period":null,"tickets":null,"service_time":null}]"#;

fn dsl(text: &str) -> shared::models::dsl::WorkflowDsl {
    let sub = submission(text).expect("the staged form parses");
    crate::workflow::workflow(&sub).expect("valid")
}

/// The gap this module closes: `workflow::from_json` alone cannot read what
/// `fidelity/bridge.rs` stages, because an array is not a `{"experiments":[…]}` object.
#[test]
fn the_hosts_own_staged_array_parses() {
    let sub = submission(STAGED).expect("a [DemandEvent] array is the default staged form");
    assert_eq!(sub.experiments.len(), 2);
    assert_eq!(sub.experiments[0].submit_time, 12.5, "arrival time carries through");
    assert_eq!(sub.experiments[0].priority, 2);
    assert_eq!(sub.experiments[0].deadline, Some(72.5));
    assert_eq!(sub.experiments[1].deadline, None, "a null deadline is None, not 0.0");
    assert!(crate::workflow::from_json(STAGED).is_err(), "which is why this module exists");
}

/// `steps` is a COUNT. One step becomes four stages once retrieve/measure/return are
/// added, and depth 4 is the host's `steps + 3` for `steps = 1`.
#[test]
fn one_sample_one_step_is_a_four_stage_chain() {
    let sub = submission(STAGED).expect("parses");
    assert_eq!(sub.experiments[0].steps.len(), 1, "one declared processing round");
    let d = dsl(STAGED);
    assert_eq!(d.steps.len(), 8, "two experiments x (retrieve + 1 + measure + return)");
    let graph = d.compile().expect("no cycle");
    assert_eq!(graph.get_dependencies("e0-s1"), vec!["e0-s0".to_string()], "chained to retrieve");
    assert_eq!(graph.get_dependencies("e0-s2"), vec!["e0-s1".to_string()]);
    assert_eq!(graph.get_dependencies("e0-s3"), vec!["e0-s2".to_string()], "return is last");
}

/// Rounds are sequential, so `steps` rounds is a chain of `steps` — not a fan-out. The
/// count is what the host's `rounds` loop produces at default config.
#[test]
fn more_steps_means_a_longer_chain_not_a_wider_one() {
    let text = r#"[{"time":0.0,"experiment_id":0,"samples":2,"steps":4,"priority":0}]"#;
    let sub = submission(text).expect("parses");
    assert_eq!(sub.experiments[0].steps.len(), 4);
    for (round, step) in sub.experiments[0].steps.iter().enumerate() {
        let want = if round == 0 { Vec::new() } else { vec![round - 1] };
        assert_eq!(step.deps, want, "round {round} must depend on exactly its predecessor");
        assert_eq!(step.samples, vec![0u16, 1], "every round takes all samples");
    }
    assert_eq!(dsl(text).steps.len(), 7, "retrieve + 4 + measure + return");
}

/// Pinning every round to one kind would pile a whole run onto one instrument class and
/// misreport facility utilization, which is half of what a distributed run measures.
#[test]
fn rounds_spread_across_the_processing_kinds() {
    let text = r#"[{"time":0.0,"experiment_id":0,"samples":1,"steps":3,"priority":0}]"#;
    let kinds: Vec<String> =
        submission(text).unwrap().experiments[0].steps.iter().map(|s| s.kind.clone()).collect();
    assert_eq!(kinds, vec!["liquid", "liquidslow", "incubate"], "in table order");
    for kind in PROCESSING_KINDS {
        assert!(crate::lab::operation_for(kind).is_ok(), "'{kind}' must map to an operation");
    }
    assert!(!PROCESSING_KINDS.contains(&"storage"), "Single/Short is storage, not processing");
}

/// Zero is not a legal workload but it is a cheap way to crash: `max(1)` matches the
/// host, whose `draw` guards `samples.max(1)` and `rounds.max(1)` the same way.
#[test]
fn a_zero_workload_still_yields_one_sample_and_one_round() {
    let text = r#"[{"time":0.0,"experiment_id":0,"samples":0,"steps":0,"priority":0}]"#;
    let sub = submission(text).expect("parses");
    assert_eq!(sub.experiments[0].samples, 1);
    assert_eq!(sub.experiments[0].steps.len(), 1);
    assert_eq!(sub.experiments[0].steps[0].samples, vec![0u16]);
}

/// An object is a hand-authored submission and must pass through with its DECLARED
/// stages, not be re-synthesized — the `--experiments` path T-232 already translates.
#[test]
fn an_object_is_a_submission_and_keeps_its_declared_stages() {
    let text = r#"{"experiments":[{"samples":2,"steps":[
        {"kind":"measure","samples":[0,1],"deps":[]},
        {"kind":"trash","samples":[0,1],"deps":[0]}]}]}"#;
    let sub = submission(text).expect("the object form parses");
    let kinds: Vec<&str> = sub.experiments[0].steps.iter().map(|s| s.kind.as_str()).collect();
    assert_eq!(kinds, vec!["measure", "trash"], "declared kinds survive untouched");
    assert!(submission("[]").expect("an empty array is not a parse error").experiments.is_empty());
    assert!(submission("7").is_err(), "a bare scalar is neither form");
}
