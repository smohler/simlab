//! Tests for [`super`]: does `WorkflowDsl::compile()` reproduce the edge set the
//! submission DECLARED? The bridge cannot call the host's `dag`, so the expected
//! graph is pinned literally — and the depth literal is the same 6 that
//! `crates/workload/src/protocol/tests.rs`'s own `wrap` test pins, which is the real cross-check.

use super::*;
use shared::models::graph::ExecutionGraph;
use std::collections::HashSet;

/// One experiment, four samples: a diverging pair that both depend on stage 0 and
/// re-converge at stage 3. Also the diamond fixture — same shape.
const FORK: &str = r#"{"experiments":[{"samples":4,"steps":[
    {"kind":"Multi/Short","samples":[0,1,2,3],"deps":[]},
    {"kind":"Single/Long","samples":[0,1],"deps":[0]},
    {"kind":"Single/Long","samples":[2,3],"deps":[0]},
    {"kind":"Multi/Short","samples":[0,1,2,3],"deps":[1,2]}]}]}"#;

/// Two stages over the SAME samples with no declared dep between them.
const SHARED: &str = r#"{"experiments":[{"samples":2,"steps":[
    {"kind":"Single/Long","samples":[0,1],"deps":[]},
    {"kind":"Multi/Long","samples":[0,1],"deps":[]}]}]}"#;

fn dsl(text: &str) -> WorkflowDsl {
    from_json(text).expect("valid submission")
}

fn graph(text: &str) -> ExecutionGraph {
    dsl(text).compile().expect("the token encoding must never produce a cycle")
}

fn edge_set(g: &ExecutionGraph) -> HashSet<(String, String)> {
    g.edges.iter().map(|e| (e.from.clone(), e.to.clone())).collect()
}

fn expect(pairs: &[(&str, &str)]) -> HashSet<(String, String)> {
    pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

/// Longest chain in stages, walked in definition order — every dep is an earlier
/// step, so one pass is enough (the same reason the host's `depth` is one pass).
fn depth(dsl: &WorkflowDsl, g: &ExecutionGraph) -> usize {
    let mut level: HashMap<&str, usize> = HashMap::new();
    for step in &dsl.steps {
        let deps = g.get_dependencies(&step.id);
        let below = deps.iter().map(|p| level[p.as_str()]).max().unwrap_or(0);
        level.insert(step.id.as_str(), below + 1);
    }
    level.values().copied().max().unwrap_or(0)
}

fn reaches(g: &ExecutionGraph, from: &str, to: &str) -> bool {
    let (mut stack, mut seen) = (g.get_dependents(from), HashSet::new());
    while let Some(n) = stack.pop() {
        if n == to {
            return true;
        }
        if seen.insert(n.clone()) {
            stack.extend(g.get_dependents(&n));
        }
    }
    false
}

/// The roundtrip: step count, edge set and depth must all match what the
/// submission declared, once the three implicit stages are counted.
#[test]
fn a_submission_compiles_to_its_own_declared_edge_set() {
    let (d, g) = (dsl(FORK), graph(FORK));
    assert_eq!(d.steps.len(), 7, "retrieve + 4 declared + measure + return");
    assert_eq!(g.nodes.len(), 7);
    let want = expect(&[
        ("e0-s0", "e0-s1"), ("e0-s1", "e0-s2"), ("e0-s1", "e0-s3"),
        ("e0-s2", "e0-s4"), ("e0-s3", "e0-s4"), ("e0-s4", "e0-s5"),
        ("e0-s5", "e0-s6"),
    ]);
    assert_eq!(edge_set(&g), want, "inferred edges must be the declared edges, exactly");
    assert_eq!(depth(&d, &g), 6, "the host pins this same 6 for the same submission");
}

/// The diamond: 1 and 2 both on 0, joined at 3. Four edges among the declared
/// stages and NEITHER sibling an ancestor of the other — a producer-only token
/// (`dep-<i>`) fails exactly here, by giving the two siblings a shared token.
#[test]
fn a_diamond_keeps_its_siblings_unordered() {
    const DECLARED: [&str; 4] = ["e0-s1", "e0-s2", "e0-s3", "e0-s4"];
    let g = graph(FORK);
    let inner: HashSet<(String, String)> = edge_set(&g)
        .into_iter()
        .filter(|(a, b)| DECLARED.contains(&a.as_str()) && DECLARED.contains(&b.as_str()))
        .collect();
    let want = expect(&[
        ("e0-s1", "e0-s2"), ("e0-s1", "e0-s3"), ("e0-s2", "e0-s4"), ("e0-s3", "e0-s4"),
    ]);
    assert_eq!(inner, want, "a diamond is exactly 4 edges");
    assert!(!reaches(&g, "e0-s2", "e0-s3"), "sibling became an ancestor of its sibling");
    assert!(!reaches(&g, "e0-s3", "e0-s2"), "sibling became an ancestor of its sibling");
}

/// Samples never enter `labware`, so sharing one orders nothing.
#[test]
fn two_stages_sharing_a_sample_stay_unordered() {
    let (d, g) = (dsl(SHARED), graph(SHARED));
    assert!(!reaches(&g, "e0-s1", "e0-s2"), "a shared SAMPLE fabricated a dependency");
    assert!(!reaches(&g, "e0-s2", "e0-s1"), "a shared SAMPLE fabricated a dependency");
    let leaked = d.steps.iter().flat_map(|s| &s.labware).find(|l| !l.contains("-dep-"));
    assert!(leaked.is_none(), "only dep tokens may be labware, found {leaked:?}");
    assert!(d.steps.iter().all(|s| s.parameters.contains_key("samples")));
}

/// Tokens are namespaced per experiment: without that, two experiments declaring
/// the same edge share a token and net links them.
#[test]
fn two_experiments_share_no_edge() {
    let one = r#"{"samples":2,"steps":[{"kind":"Multi/Short","samples":[0,1],"deps":[]},
        {"kind":"Single/Short","samples":[0,1],"deps":[0]}]}"#;
    let g = graph(&format!(r#"{{"experiments":[{one},{one}]}}"#));
    assert_eq!(g.nodes.len(), 10, "two experiments of 2 declared + 3 implicit stages");
    let crossing = g.edges.iter().find(|e| e.from[..2] != e.to[..2]);
    assert!(crossing.is_none(), "experiments must not be linked: {crossing:?}");
}

/// Durations ride as `duration_min` in SIMULATED MINUTES, and ONLY a declared one
/// does. An omitted duration briefly became the step's instrument's per-slot mean
/// (T-242); S-23 deleted that, so the key is absent instead — absent means "however
/// long that instrument takes", and the host owns that draw (S-38).
#[test]
fn a_declared_duration_is_honored_and_an_omitted_one_carries_no_key() {
    let text = r#"{"experiments":[{"samples":1,"steps":[
        {"kind":"Single/Long","samples":[0],"deps":[],"duration":240.0},
        {"kind":"Multi/Short","samples":[0],"deps":[0]}]}]}"#;
    let d = dsl(text);
    assert_eq!(d.steps[1].parameters["duration_min"].as_f64(), Some(240.0));
    for i in [0, 2, 3, 4] {
        let step = &d.steps[i];
        assert!(!step.parameters.contains_key("duration_min"), "step {i}: {step:?}");
    }
}

#[test]
fn every_advertised_kind_maps_to_an_operation() {
    for name in crate::lab::kind_names() {
        assert!(operation(name).is_ok(), "advertised kind '{name}' does not map");
    }
    assert!(operation("centrifuge").unwrap_err().contains("Single/Long"), "must list the classes");
}

/// A forward dep cannot be tolerated: net reads direction from definition order,
/// so it would silently come back REVERSED rather than rejected.
#[test]
fn a_forward_or_self_dependency_and_an_empty_submission_are_rejected() {
    let forward = r#"{"experiments":[{"samples":1,"steps":[
        {"kind":"Multi/Short","samples":[0],"deps":[1]},
        {"kind":"Multi/Short","samples":[0],"deps":[]}]}]}"#;
    let itself = r#"{"experiments":[{"samples":1,"steps":[
        {"kind":"Multi/Short","samples":[0],"deps":[0]}]}]}"#;
    for text in [forward, itself] {
        let e = from_json(text).expect_err("should have been rejected");
        assert!(e.contains("not earlier than it"), "{e}");
    }
    assert!(from_json(r#"{"experiments":[]}"#).unwrap_err().contains("no experiments"));
    let bare = r#"{"experiments":[{"samples":1,"steps":[]}]}"#;
    assert!(from_json(bare).unwrap_err().contains("no steps"));
}
