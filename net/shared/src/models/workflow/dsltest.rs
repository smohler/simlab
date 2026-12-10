// Moved out of `shared/src/models/workflow/dsl.rs` (its inline `mod tests`) to
// bring that file under the 250-line limit. Behavior-preserving: every
// assertion is carried over verbatim; the repeated `StepDsl::simple(...)`
// boilerplate is now built by the local `step` helper.

use crate::models::dsl::{StepDsl, WorkflowDsl};
use crate::models::operation::Operation;
use std::collections::HashMap;

/// Build a parameter-less step from string slices.
fn step(id: &str, operation: Operation, labware: &[&str]) -> StepDsl {
    let labware = labware.iter().map(|l| (*l).to_string()).collect();
    StepDsl::simple(id.to_string(), operation, labware)
}

/// Build a workflow from parameter-less steps.
fn workflow(name: &str, steps: Vec<StepDsl>) -> WorkflowDsl {
    WorkflowDsl::new(name.to_string(), steps)
}

/// `(from, to, shared_labware)` dependency tuple for assertions.
fn dep(from: &str, to: &str, labware: &str) -> (String, String, Vec<String>) {
    (from.to_string(), to.to_string(), vec![labware.to_string()])
}

#[test]
fn test_workflow_creation() {
    let steps = vec![
        step("step1", Operation::Transfer, &["plate-A"]),
        step("step2", Operation::Seal, &["plate-A"]),
    ];

    let workflow = workflow("test-workflow", steps);
    assert_eq!(workflow.name, "test-workflow");
    assert_eq!(workflow.steps.len(), 2);
}

#[test]
fn test_step_uses_labware() {
    let step = step("step1", Operation::Transfer, &["plate-A", "plate-B"]);

    assert!(step.uses_labware("plate-A"));
    assert!(step.uses_labware("plate-B"));
    assert!(!step.uses_labware("plate-C"));
}

#[test]
fn test_step_shares_labware() {
    let step1 = step("step1", Operation::Transfer, &["plate-A", "plate-B"]);
    let step2 = step("step2", Operation::Seal, &["plate-B"]);

    assert!(step1.shares_labware_with(&step2));
    assert!(step2.shares_labware_with(&step1));
}

#[test]
fn test_step_shares_no_labware() {
    let step1 = step("step1", Operation::Transfer, &["plate-A", "plate-B"]);
    let step3 = step("step3", Operation::Read, &["plate-C"]);

    assert!(!step1.shares_labware_with(&step3));
}

#[test]
fn test_step_with_parameters() {
    let mut params = HashMap::new();
    params.insert("volume".to_string(), serde_json::json!(100));
    params.insert("speed".to_string(), serde_json::json!("fast"));

    let step = StepDsl::new(
        "step1".to_string(),
        Operation::Transfer,
        vec!["plate-A".to_string()],
        params,
    );

    assert_eq!(step.parameters.len(), 2);
    assert_eq!(step.parameters["volume"], 100);
    assert_eq!(step.parameters["speed"], "fast");
}

#[test]
fn test_workflow_serialization() {
    let workflow = workflow(
        "test",
        vec![step("step1", Operation::Transfer, &["plate-A"])],
    );

    let json = serde_json::to_string(&workflow).unwrap();
    let deserialized: WorkflowDsl = serde_json::from_str(&json).unwrap();

    assert_eq!(workflow, deserialized);
}

#[test]
fn test_step_serialization() {
    let mut params = HashMap::new();
    params.insert("volume".to_string(), serde_json::json!(50));

    let step = StepDsl::new(
        "step1".to_string(),
        Operation::Dispense,
        vec!["plate-A".to_string()],
        params,
    );

    let json = serde_json::to_string(&step).unwrap();
    let deserialized: StepDsl = serde_json::from_str(&json).unwrap();

    assert_eq!(step, deserialized);
}

#[test]
fn test_get_shared_labware() {
    let step1 = step(
        "step1",
        Operation::Transfer,
        &["plate-A", "plate-B", "plate-C"],
    );
    let step2 = step("step2", Operation::Seal, &["plate-B", "plate-D"]);

    let shared = step1.get_shared_labware(&step2);
    assert_eq!(shared.len(), 1);
    assert!(shared.contains(&"plate-B".to_string()));
}

#[test]
fn test_infer_dependencies_sequential() {
    let steps = vec![
        step("step1", Operation::Transfer, &["plate-A"]),
        step("step2", Operation::Seal, &["plate-A"]),
        step("step3", Operation::Read, &["plate-A"]),
    ];
    let deps = workflow("test", steps).infer_dependencies();

    // Should have 3 dependencies: 1->2, 2->3, 1->3 (all share plate-A)
    assert_eq!(deps.len(), 3);
    assert!(deps.contains(&dep("step1", "step2", "plate-A")));
    assert!(deps.contains(&dep("step2", "step3", "plate-A")));
    assert!(deps.contains(&dep("step1", "step3", "plate-A")));
}

#[test]
fn test_infer_dependencies_parallel() {
    let steps = vec![
        step("step1", Operation::Seal, &["plate-A"]),
        step("step2", Operation::Seal, &["plate-B"]),
        step("step3", Operation::Seal, &["plate-C"]),
    ];
    let deps = workflow("parallel", steps).infer_dependencies();

    // No shared labware, so no dependencies
    assert_eq!(deps.len(), 0);
}

#[test]
fn test_infer_dependencies_diamond() {
    let steps = vec![
        step(
            "start",
            Operation::Transfer,
            &["source", "plate-A", "plate-B"],
        ),
        step("branch-a", Operation::Incubate, &["plate-A"]),
        step("branch-b", Operation::Shake, &["plate-B"]),
        step("end", Operation::Read, &["plate-A", "plate-B"]),
    ];
    let deps = workflow("diamond", steps).infer_dependencies();

    // start -> branch-a (plate-A)
    // start -> branch-b (plate-B)
    // start -> end (plate-A, plate-B)
    // branch-a -> end (plate-A)
    // branch-b -> end (plate-B)
    assert_eq!(deps.len(), 5);
}

#[test]
fn test_compile_valid_workflow() {
    let steps = vec![
        step("step1", Operation::Transfer, &["plate-A"]),
        step("step2", Operation::Seal, &["plate-A"]),
    ];
    let result = workflow("test", steps).compile();

    assert!(result.is_ok());
    let graph = result.unwrap();
    assert_eq!(graph.name, "test");
    assert_eq!(graph.nodes.len(), 2);
    assert_eq!(graph.edges.len(), 1);
}

#[test]
fn test_compile_detects_cycle() {
    // This is tricky - cycles can't be created through labware dependencies alone
    // since dependencies are inferred from step order in the DSL
    // But we can test the error handling if we manually create a cycle

    // For now, just verify that a valid workflow compiles without cycle errors
    let steps = vec![
        step("step1", Operation::Transfer, &["plate-A"]),
        step("step2", Operation::Seal, &["plate-B"]),
    ];

    assert!(workflow("acyclic", steps).compile().is_ok());
}

const WORKFLOW_JSON: &str = r#"{
  "name": "test-workflow",
  "steps": [
    { "id": "step1", "operation": "transfer", "labware": ["plate-A"],
      "parameters": { "volume": 100 } },
    { "id": "step2", "operation": "seal", "labware": ["plate-A"] }
  ]
}"#;

#[test]
fn test_json_deserialization() {
    let workflow: WorkflowDsl = serde_json::from_str(WORKFLOW_JSON).unwrap();
    assert_eq!(workflow.name, "test-workflow");
    assert_eq!(workflow.steps.len(), 2);
    assert_eq!(workflow.steps[0].id, "step1");
    assert_eq!(workflow.steps[0].operation, Operation::Transfer);
    assert_eq!(workflow.steps[1].id, "step2");
}
