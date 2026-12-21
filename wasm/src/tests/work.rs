use crate::*;

const SCREENS: &str = r#"{"total_experiments": 60, "samples_min": 2, "samples_max": 3, "steps_min": 3, "steps_max": 5}"#;

fn json(s: &str) -> serde_json::Value {
    serde_json::from_str(s).expect("valid JSON out")
}

/// The page draws the engine's own graphs: these are `demand::generate`'s first events'
/// DAGs, step for step, with each class stated as capacity x duration.
#[test]
fn sample_dags_are_the_generated_weeks_own_graphs() {
    let out = json(&sample_dags(SCREENS, "", 42, 3));
    let dags = out["dags"].as_array().unwrap();
    let p: simlab::parameters::Parameters = serde_json::from_str(SCREENS).unwrap();
    let events = simlab::demand::generate(&p, 42);
    assert_eq!(dags.len(), 3);
    for (d, e) in dags.iter().zip(&events) {
        let dag = e.dag.as_ref().expect("every generated event carries its plan");
        assert_eq!(d["steps"].as_array().unwrap().len(), dag.steps.len());
        assert_eq!(d["samples"].as_u64(), Some(e.samples as u64));
        assert_eq!(d["steps"][0]["class"], "Storage", "every experiment starts at storage");
        assert_eq!(d["steps"][1]["deps"], serde_json::json!(dag.steps[1].deps));
    }
}

/// A fixed workload (one plate, one round) has its plan drawn at arrival like any other since
/// rebuild slice 4, so its graph is retrieve, one processing step that names its class (one the
/// layout holds, never storage), measure, return.
#[test]
fn a_fixed_workload_is_drawn_as_its_plans_chain_every_step_classed() {
    let out = json(&sample_dags(r#"{"total_experiments": 10}"#, "", 42, 1));
    let d = &out["dags"][0];
    assert!(d.get("declared").is_none(), "no drawn walk is left to tell apart: {d}");
    let classes: Vec<_> = d["steps"].as_array().unwrap().iter().map(|s| s["class"].as_str().expect("a class").to_string()).collect();
    assert_eq!((classes.len(), classes[0].as_str(), classes[2].as_str(), classes[3].as_str()), (4, "Storage", "Single/Long", "Storage"));
    assert!(["Multi/Short", "Multi/Long", "Single/Long"].contains(&classes[1].as_str()), "{classes:?}");
    assert_eq!(d["steps"][3]["deps"], serde_json::json!([2]));
}

/// The Start view draws a random week's experiments as plate lanes, each step with its minutes and
/// each discarded plate ending in the trash: both are the plan's own, drawn at arrival.
#[test]
fn sample_dags_carry_each_steps_drawn_minutes_and_the_plates_thrown_away() {
    let params = r#"{"total_experiments": 60, "samples_min": 3, "samples_max": 4, "steps_min": 2, "steps_max": 4, "trash_probability": 0.5}"#;
    let out = json(&sample_dags(params, "", 42, 20));
    let p: simlab::parameters::Parameters = serde_json::from_str(params).unwrap();
    let events = simlab::demand::generate(&p, 42);
    let mut trashed = 0;
    for (d, e) in out["dags"].as_array().unwrap().iter().zip(&events) {
        let dag = e.dag.as_ref().unwrap();
        let minutes: Vec<f64> = d["steps"].as_array().unwrap().iter().map(|s| s["minutes"].as_f64().expect("minutes")).collect();
        assert_eq!(minutes, dag.steps.iter().map(|s| s.duration).collect::<Vec<_>>());
        assert_eq!(d["trash"], serde_json::json!(dag.trash));
        trashed += dag.trash.len();
    }
    assert!(trashed > 0, "a half chance over 20 experiments of 3-4 plates throws some away");
}

#[test]
fn an_impossible_layout_is_a_message_not_a_panic() {
    assert!(json(&sample_dags(r#"{"ipb_num": 4}"#, "", 42, 1))["error"].as_str().unwrap().contains("ipb_num"));
}

/// "Save as a file" then run that file: the same week, every result equal.
#[test]
fn a_saved_week_runs_as_the_run_it_came_from() {
    let saved = json(&week_file(SCREENS, "", 42));
    assert_eq!((saved["experiments"].as_u64(), saved["caveats"].as_array().unwrap().len()), (Some(60), 0));
    let text = saved["text"].as_str().unwrap();
    assert_eq!(json(&simulate_experiments(SCREENS, text, "", 42)), json(&simulate(SCREENS, 42)));
    let described = json(&describe_experiments(SCREENS, text, "", 42));
    assert_eq!((described["experiments"].as_u64(), described["samples"].clone()), (Some(60), serde_json::json!([2, 3])));
}

const LAB: &str = r#"{ "bench": [ { "name": "A", "instruments": [
  { "name": "Hotel", "capacity": "storage", "processing_time": 2 },
  { "name": "Handler", "capacity": "multi", "duration": "short", "processing_time": 9 },
  { "name": "Reader", "capacity": "single", "duration": "long", "processing_time": 6 },
  { "name": "Bin", "capacity": "trash" } ] } ] }"#;

/// SCREENS with the class mix set to what `LAB` holds: no Multi/Long, so a positive weight on it
/// would fail in routing (the plan never looks at the lab).
const LAB_SCREENS: &str = r#"{"total_experiments": 60, "samples_min": 2, "samples_max": 3, "steps_min": 3, "steps_max": 5, "class_mix": [1, 1, 0]}"#;

/// On a declared lab the saved week is the week the parameters draw (`class_mix` weights Multi/Long
/// at 0, as the lab holds none), and runs as `simulate_lab` ran it.
#[test]
fn a_lab_week_saves_and_runs_on_the_lab() {
    let saved = json(&week_file(LAB_SCREENS, LAB, 7));
    let text = saved["text"].as_str().unwrap();
    assert!(!text.contains("Multi/Long"), "a class the lab lacks was written");
    assert_eq!(saved["caveats"], serde_json::json!([]), "each class's instruments share a time, so the file is exact");
    assert_eq!(json(&simulate_experiments(LAB_SCREENS, text, LAB, 7)), json(&simulate_lab(LAB_SCREENS, LAB, 7)));
}

/// On a lab that names its measuring types the preview draws each measurement on the class its
/// run measures at (#130): `LAB` with a Single/Short plate reader named in `[lab] measure`, so no
/// measurement is drawn Single/Long. Before, the preview drew every measurement Single/Long.
#[test]
fn the_preview_draws_the_measurement_its_run_takes() {
    let lab = LAB.replacen("{ \"bench\"", "{ \"lab\": { \"measure\": [\"Plate reader\"] }, \"bench\"", 1).replacen(
        "{ \"name\": \"Bin\"", "{ \"name\": \"Plate\", \"type\": \"Plate reader\", \"capacity\": \"single\", \"duration\": \"short\", \"processing_time\": 3 },\n  { \"name\": \"Bin\"", 1);
    let out = json(&sample_dags(LAB_SCREENS, &lab, 7, 10));
    let dags = out["dags"].as_array().unwrap_or_else(|| panic!("{out}"));
    let measured = |d: &serde_json::Value| d["steps"].as_array().map(|s| s[s.len() - 2]["class"].clone());
    assert!(dags.len() == 10 && dags.iter().all(|d| measured(d) == Some(serde_json::json!("Single/Short"))), "{out}");
}

#[test]
fn a_bad_file_answers_with_the_reason() {
    let forward = r#"{"experiments":[{"samples":1,"steps":[{"kind":"Multi/Short","samples":[0],"deps":[1]}]}]}"#;
    let e = json(&simulate_experiments("{}", forward, "", 1));
    assert!(e["error"].as_str().unwrap().contains("not earlier"), "{e}");
    assert!(json(&describe_experiments("{}", "{ nope", "", 42))["error"].as_str().unwrap().starts_with("experiments file"));
    let slow = forward.replace(r#""deps":[1]"#, r#""deps":[]"#).replace("Multi/Short", "Multi/Long");
    assert!(json(&simulate_experiments("{}", &slow, LAB, 1))["error"].as_str().unwrap().contains("Multi/Long"));
}

/// A params blob the engine cannot read is refused by every entry, never run as the command
/// line's defaults: one fractional count (`bpa_num: 5.5` is not a usize) used to swap the
/// whole configuration for a 10 x 10 lab with 1-plate work, and the page described that run as
/// the person's own.
#[test]
fn an_unreadable_params_blob_is_an_error_not_the_defaults() {
    let bad = r#"{"bpa_num": 5.5, "ipb_num": 5}"#;
    let file = r#"{"experiments":[{"samples":1,"steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}]}"#;
    for out in [
        crate::simulate(bad, 42),
        simulate_lab(bad, r#"{"lab":{},"transit":{},"bench":[]}"#, 42),
        sample_dags(bad, "", 42, 1),
        simulate_experiments(bad, file, "", 42),
        describe_experiments(bad, file, "", 42),
        week_file(bad, "", 42),
        summarize(bad, "", "", 42),
    ] {
        assert!(json(&out)["error"].as_str().is_some_and(|e| e.starts_with("params: ")), "{out}");
    }
}
