use crate::*;

const LAB: &str = r#"{
  "lab": { "name": "Page" },
  "transit": { "within_bench": 0.5 },
  "bench": [
    { "name": "A", "instruments": [
      { "name": "Hotel", "capacity": "single", "duration": "short", "processing_time": 2 },
      { "name": "Handler", "capacity": "multi", "duration": "short",
        "processing_time": { "distribution": "normal", "mean": 12.0, "std_dev": 1.0 } } ] },
    { "name": "B", "instruments": [
      { "name": "Reader", "capacity": "single", "duration": "long", "processing_time": 6 },
      { "name": "Bin", "capacity": "trash" } ] }
  ]
}"#;

fn json(s: &str) -> serde_json::Value {
    serde_json::from_str(s).expect("valid JSON out")
}

#[test]
fn a_lab_runs_and_its_graph_carries_the_names() {
    let out = json(&simulate_lab(r#"{"total_experiments": 30, "class_mix": [1, 1, 0]}"#, LAB, 42));
    assert_eq!(out["results"]["total"], 30, "{out}");
    let nodes = out["graph"]["nodes"].as_array().unwrap();
    let names: Vec<&str> = nodes.iter().map(|n| n["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Hotel", "Handler", "Reader", "Bin"]);
    assert_eq!(out["graph"]["lab"]["benches"], serde_json::json!(["A", "B"]));
}

/// Ratios that `Parameters::validate` would refuse for the RANDOM layout are no business
/// of a declared one: a page whose layout tab is mid-edit must still run its lab.
#[test]
fn layout_parameters_a_lab_replaces_do_not_refuse_it() {
    let out = json(&simulate_lab(r#"{"total_experiments": 10, "ipb_num": 1, "class_mix": [1, 1, 0]}"#, LAB, 1));
    assert!(out.get("error").is_none(), "{out}");
}

#[test]
fn an_unwalkable_or_malformed_lab_is_an_error_not_a_panic() {
    let no_storage = LAB.replace(r#""capacity": "single", "duration": "short""#, r#""capacity": "multi", "duration": "long""#);
    assert!(json(&simulate_lab("{}", &no_storage, 1))["error"].as_str().unwrap().contains("single/short"));
    assert!(json(&simulate_lab("{}", "{ not json", 1))["error"].as_str().unwrap().starts_with("lab:"));
    let empty_bench = LAB.replace(r#"{ "name": "Reader""#, r#"{ "nameX": "Reader""#);
    assert!(json(&simulate_lab("{}", &empty_bench, 1)).get("error").is_some());
}

#[test]
fn toml_round_trips_through_the_page_shape() {
    let toml = lab_to_toml(LAB);
    assert!(toml.contains("[[bench]]") && toml.contains("name = \"Handler\""), "{toml}");
    // As manifests, not raw JSON: `2` and `2.0` are the same minutes.
    let back: lab_manifest::Manifest = serde_json::from_str(&lab_from_toml(&toml)).unwrap();
    assert_eq!(back, serde_json::from_str::<lab_manifest::Manifest>(LAB).unwrap());
}

#[test]
fn a_bad_toml_import_reports_where() {
    let out = json(&lab_from_toml("[[bench]]\nname = \"B\"\ninstruments = [{ name = \"x\", capacity = \"huge\" }]"));
    assert!(out["error"].as_str().unwrap().contains("line 3"), "{out}");
}

/// A class `class_mix` weights that the lab holds no instrument of is an `{"error": ...}` naming
/// the class and both remedies, not the routing panic it was; a weight of 0 lifts it.
#[test]
fn a_weighted_class_the_lab_lacks_is_an_error_naming_the_remedies() {
    let out = json(&simulate_lab(r#"{"total_experiments": 10, "class_mix": [1, 1, 1]}"#, LAB, 1));
    let e = out["error"].as_str().expect("an error").to_string();
    assert!(e.contains("Multi/Long") && e.contains("add a Multi/Long") && e.contains("weight to 0"), "{e}");
}

/// The random layout answers the same way through `simulate` (no `panic!`: S-166's panic is
/// for the ratios, this is a different refusal with an error channel).
#[test]
fn the_random_layout_answers_an_error_for_a_class_it_does_not_hold() {
    let out = json(&simulate(r#"{"node_type_ratios":[0.4,0.4,0,0,0.2],"samples":1,"steps":1}"#, 42));
    assert!(out["error"].as_str().unwrap().contains("Multi/Short"), "{out}");
}
