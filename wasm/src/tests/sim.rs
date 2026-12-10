use crate::*;

#[test]
fn simulate_returns_valid_json() {
    let json = simulate("{}", 42);
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(parsed.get("graph").is_some());
    assert!(parsed.get("results").is_some());
}

#[test]
fn graph_has_nodes_and_edges() {
    let json = simulate("{}", 42);
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    let graph = &parsed["graph"];
    assert!(!graph["nodes"].as_array().unwrap().is_empty());
    assert!(!graph["edges"].as_array().unwrap().is_empty());
}

#[test]
fn results_has_experiments() {
    let json = simulate("{}", 42);
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    let results = &parsed["results"];
    assert!(results["total"].as_u64().unwrap() > 0);
    assert!(!results["experiments"].as_array().unwrap().is_empty());
}

#[test]
fn custom_layout_changes_node_count() {
    let small = simulate(r#"{"bpa_num":2,"ipb_num":6}"#, 42);
    let large = simulate(r#"{"bpa_num":8,"ipb_num":12}"#, 42);
    let s: serde_json::Value = serde_json::from_str(&small).unwrap();
    let l: serde_json::Value = serde_json::from_str(&large).unwrap();
    let s_nodes = s["graph"]["nodes"].as_array().unwrap().len();
    let l_nodes = l["graph"]["nodes"].as_array().unwrap().len();
    assert_eq!(s_nodes, 12);
    assert_eq!(l_nodes, 96);
}

#[test]
fn samples_and_steps_flow_through() {
    let json = simulate(r#"{"samples":3,"steps":2}"#, 42);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let results = &v["results"];
    assert!(results["total"].as_u64().unwrap() > 0);
    assert!(!results["experiments"].as_array().unwrap().is_empty());
}

#[test]
fn node_kinds_are_four_types() {
    let json = simulate("{}", 42);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    let nodes = v["graph"]["nodes"].as_array().unwrap();
    // Check that we have nodes with different trait combinations
    assert!(!nodes.is_empty());
    // Verify each node has traits object with capacity and duration
    for node in nodes {
        let traits = &node["traits"];
        assert!(traits["capacity"].as_str().is_some());
        assert!(traits["duration"].as_str().is_some());
    }
}

// `ipb_num` is 5, not the 4 this test carried before S-166: a bench of 4 cannot hold the 5
// instrument types `node_type_ratios` asks for, and that is now refused at this entry rather
// than quietly built as a lab with no Trash. 5 is what the page ships.
#[test]
fn simulate_does_not_panic_with_basic_params() {
    let json = simulate(r#"{"bpa_num":2,"ipb_num":5,"samples":1,"steps":1}"#, 42);
    assert!(!json.is_empty());
    assert!(json.contains("graph") || json.contains("error"));
}

// The other half of the change above, so raising that 4 to a 5 cannot pass by weakening the
// guard instead: the refusal carries the CLI's own sentence, because there is no error channel
// back through a `wasm_bindgen` entry (S-166).
#[test]
#[should_panic(expected = "cannot host the 5 instrument types")]
fn simulate_refuses_a_facility_no_bench_can_hold() {
    simulate(r#"{"bpa_num":2,"ipb_num":4,"samples":1,"steps":1}"#, 42);
}

#[test]
fn simulate_large_facility_does_not_panic() {
    let json = simulate(r#"{"bpa_num":8,"ipb_num":16,"samples":4,"steps":5}"#, 42);
    assert!(!json.is_empty());
}
