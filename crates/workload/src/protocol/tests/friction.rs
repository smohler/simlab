//! Issue #34: what tripped a person writing a file by hand. Each test failed before the fix.

use super::*;

/// One step of `kind` on a one-plate experiment.
fn of_kind(kind: &str) -> String {
    format!(r#"{{"experiments":[{{"samples":1,"steps":[{{"kind":"{kind}","samples":[0],"deps":[]}}]}}]}}"#)
}

/// A manifest's class label names the same class as the kind it stands for, case and spaces aside.
#[test]
fn a_class_label_is_a_kind() {
    let class = |k: &str| load_ok(&of_kind(k))[0].dag.as_ref().unwrap().steps[1].kind;
    for (label, kind) in [("Multi/Short", "liquid"), ("multi/long", "liquidslow"), ("Single / Long", "incubate"), ("SINGLE/LONG", "measure")] {
        assert_eq!(class(label), class(kind), "{label}");
    }
}

/// An unknown kind's refusal lists the class labels as well.
#[test]
fn an_unknown_kind_lists_the_classes_too() {
    let e = err(&of_kind("pipette"));
    assert!(e.contains("Multi/Short") && e.contains("liquid"), "{e}");
}

/// A bare list is told what the file is, not "invalid type: map, expected a sequence".
#[test]
fn a_bare_list_is_told_the_files_shape() {
    let e = err(r#"[{"samples":1,"steps":[{"kind":"liquid","samples":[0],"deps":[]}]}]"#);
    assert!(e.contains(r#"{ "experiments": [ ... ] }"#), "{e}");
}

/// `"measure": []` leaves the plan with no measurement stage: its steps are the whole of it.
#[test]
fn measuring_no_plate_leaves_no_measurement_stage() {
    let text = r#"{"experiments":[{"samples":1,"measure":[],"steps":[{"kind":"liquid","samples":[0],"deps":[]}]}]}"#;
    let dag = load_ok(text)[0].dag.clone().unwrap();
    let params = Parameters::default();
    let plan = crate::paths::plan::Plan::from_dag(&dag, &crate::graph::Graph::simple(&params), &params);
    assert_eq!(plan.steps.len(), 1, "the one declared step and nothing after it");
}
