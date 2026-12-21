//! Issue #27: a step's `spawns` is an event of its own, linked to its parent step through
//! `finalize`, and written back where it came from.

use super::*;

/// A plate at 50 whose second step spawns media, and a plate at 10 that spawns nothing.
const FILE: &str = r#"{"experiments":[
    {"submit_time":50,"samples":1,"measure":[],"steps":[
        {"kind":"Single/Long","samples":[0],"deps":[]},
        {"kind":"Multi/Short","samples":[0],"deps":[0],"spawns":{"name":"media","samples":1,"due_in":60,"steps":[{"kind":"Multi/Long","samples":[0],"deps":[]}]}}]},
    {"submit_time":10,"samples":1,"steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}]}"#;

/// Three events in arrival order: the plate at 10 (id 0), the plate at 50 (id 1), and its media,
/// linked to id 1's step 1 although finalize renumbered it.
#[test]
fn derived_work_is_linked_to_its_renumbered_parent() {
    let ev = load_ok(FILE);
    let links: Vec<Option<(usize, u16)>> = ev.iter().map(|e| e.dag.as_ref().unwrap().spawned.map(|s| (s.parent, s.step))).collect();
    assert_eq!(links, [None, None, Some((1, 1))]);
    assert_eq!(ev[1].time, 50.0);
}

/// Written back, the media is its parent step's `spawns` again, and the file reads as it did.
#[test]
fn derived_work_round_trips_through_a_file() {
    let params = Parameters::default();
    let graph = crate::graph::Graph::simple(&params);
    let sub = export::week(&load_ok(FILE), (&graph, &params), 42).expect("writable");
    assert_eq!(sub.experiments.len(), 2);
    let again = load_ok(&serde_json::to_string(&sub).unwrap());
    let links: Vec<_> = again.iter().map(|e| e.dag.as_ref().unwrap().spawned.map(|s| (s.parent, s.step, s.due_in))).collect();
    assert_eq!(links, [None, None, Some((1, 1, Some(60.0)))]);
}

/// What derived work may not say, by name.
#[test]
fn a_derived_experiment_takes_due_in_only() {
    let with = |extra: &str| FILE.replace(r#""due_in":60"#, extra);
    assert!(err(&with(r#""deadline":60"#)).contains("due_in, not deadline"));
    let counted = r#"{"experiments":[{"count":2,"samples":1,"steps":[{"kind":"Multi/Short","samples":[0],"deps":[],"spawns":{"samples":1,"steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}}]}]}"#;
    assert!(err(counted).contains("counted entry may not spawn"));
}
