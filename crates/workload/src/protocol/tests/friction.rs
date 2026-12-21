//! Issue #34: what tripped a person writing a file by hand. Each test failed before the fix.

use super::*;

/// One step of `kind` on a one-plate experiment.
fn of_kind(kind: &str) -> String {
    format!(r#"{{"experiments":[{{"samples":1,"steps":[{{"kind":"{kind}","samples":[0],"deps":[]}}]}}]}}"#)
}

/// A step names its class, case and spaces aside, Single/Short included (#131: it had no kind).
#[test]
fn a_class_label_is_a_kind() {
    use crate::graph::{NodeCapacity::*, NodeDuration::*, NodeTraits};
    let class = |k: &str| load_ok(&of_kind(k))[0].dag.as_ref().unwrap().steps[1].kind;
    let want = [("Multi/Short", MultiSample, ShortDuration), ("multi/long", MultiSample, LongDuration), ("Single / Long", SingleSample, LongDuration), ("SINGLE/SHORT", SingleSample, ShortDuration)];
    for (label, capacity, duration) in want {
        assert_eq!(class(label), NodeTraits::new(capacity, duration), "{label}");
    }
}

/// An unknown kind's refusal lists the class labels a step may name.
#[test]
fn an_unknown_kind_lists_the_classes() {
    let e = err(&of_kind("pipette"));
    assert!(["Single/Short", "Single/Long", "Multi/Short", "Multi/Long", "Storage", "Trash"].iter().all(|c| e.contains(c)), "{e}");
}

/// The instrument words a file once named a class by are refused, and the refusal names the class
/// words to use instead (#131): `liquid` ran on a Multi/Short instrument once liquid handlers were
/// Multi/Long, a centrifuge or a dispenser.
#[test]
fn an_instrument_word_is_refused_naming_the_classes() {
    for word in ["liquid", "liquidfast", "liquidslow", "incubate", "measure", "Liquid"] {
        let e = err(&of_kind(word));
        assert!(e.contains(&format!("kind '{word}' names an instrument, not a class")) && e.contains("Multi/Long") && e.contains("Single/Short"), "{e}");
    }
}

/// A bare list is told what the file is, not "invalid type: map, expected a sequence".
#[test]
fn a_bare_list_is_told_the_files_shape() {
    let e = err(r#"[{"samples":1,"steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}]"#);
    assert!(e.contains(r#"{ "experiments": [ ... ] }"#), "{e}");
}

/// `"measure": []` leaves the plan with no measurement stage: its steps are the whole of it.
#[test]
fn measuring_no_plate_leaves_no_measurement_stage() {
    let text = r#"{"experiments":[{"samples":1,"measure":[],"steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}]}"#;
    let dag = load_ok(text)[0].dag.clone().unwrap();
    let params = Parameters::default();
    let plan = crate::paths::plan::Plan::from_dag(&dag, &crate::graph::Graph::simple(&params), &params);
    assert_eq!(plan.steps.len(), 1, "the one declared step and nothing after it");
}
