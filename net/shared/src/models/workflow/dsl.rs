use crate::models::graph::{ExecutionGraph, GraphEdge, GraphNode};
use crate::models::operation::Operation;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Workflow defined in DSL format
/// This is the user-facing format for defining lab workflows
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowDsl {
    /// Name of the workflow
    pub name: String,
    /// List of steps in the workflow
    pub steps: Vec<StepDsl>,
}

impl WorkflowDsl {
    pub fn new(name: String, steps: Vec<StepDsl>) -> Self {
        Self { name, steps }
    }
}

/// A single step in a workflow
/// Dependencies are NOT explicitly specified - they are inferred from labware usage
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepDsl {
    /// Unique identifier for this step
    pub id: String,
    /// Operation to perform (device-agnostic)
    pub operation: Operation,
    /// List of labware involved in this operation
    /// Dependencies are inferred: if step B uses labware that step A used, B depends on A
    pub labware: Vec<String>,
    /// Parameters for the operation (not validated at this level)
    /// These are treated as opaque key-value pairs
    #[serde(default)]
    pub parameters: HashMap<String, serde_json::Value>,
}

impl StepDsl {
    pub fn new(
        id: String,
        operation: Operation,
        labware: Vec<String>,
        parameters: HashMap<String, serde_json::Value>,
    ) -> Self {
        Self {
            id,
            operation,
            labware,
            parameters,
        }
    }

    /// Helper to create a step with no parameters
    pub fn simple(id: String, operation: Operation, labware: Vec<String>) -> Self {
        Self::new(id, operation, labware, HashMap::new())
    }

    /// Check if this step uses any of the given labware
    pub fn uses_labware(&self, labware_id: &str) -> bool {
        self.labware.iter().any(|l| l == labware_id)
    }

    /// Check if this step shares any labware with another step
    pub fn shares_labware_with(&self, other: &StepDsl) -> bool {
        self.labware.iter().any(|l| other.labware.contains(l))
    }

    /// Get the set of shared labware between this step and another
    pub fn get_shared_labware(&self, other: &StepDsl) -> Vec<String> {
        self.labware
            .iter()
            .filter(|l| other.labware.contains(l))
            .cloned()
            .collect()
    }
}

impl WorkflowDsl {
    /// Infer dependencies between steps based on labware usage
    /// Returns a list of (from_step_id, to_step_id, shared_labware) tuples
    /// Dependencies are created when two steps share labware, with earlier steps depending on later ones
    pub fn infer_dependencies(&self) -> Vec<(String, String, Vec<String>)> {
        let mut dependencies = Vec::new();

        // Compare each pair of steps
        for (i, step_a) in self.steps.iter().enumerate() {
            for step_b in self.steps.iter().skip(i + 1) {
                let shared = step_a.get_shared_labware(step_b);

                if !shared.is_empty() {
                    // step_a comes before step_b in the workflow definition
                    // Therefore step_b depends on step_a
                    dependencies.push((step_a.id.clone(), step_b.id.clone(), shared));
                }
            }
        }

        dependencies
    }

    /// Create one graph node per DSL step
    fn add_nodes(&self, graph: &mut ExecutionGraph) {
        for step in &self.steps {
            graph.add_node(GraphNode::new(
                step.id.clone(),
                step.operation,
                step.labware.clone(),
                step.parameters.clone(),
            ));
        }
    }

    /// Add edges for every inferred labware dependency
    fn add_inferred_edges(&self, graph: &mut ExecutionGraph) {
        for (from, to, shared_labware) in self.infer_dependencies() {
            graph.add_edge(GraphEdge::new(from, to, shared_labware));
        }
    }

    /// Compile the DSL workflow into an executable graph
    /// Returns Ok(graph) if valid, Err(message) if the workflow contains cycles
    pub fn compile(&self) -> Result<ExecutionGraph, String> {
        let mut graph = ExecutionGraph::new(self.name.clone());
        self.add_nodes(&mut graph);
        self.add_inferred_edges(&mut graph);

        // Validate: check for cycles
        if graph.has_cycle() {
            return Err(format!(
                "Workflow '{}' contains cycles and cannot be executed",
                self.name
            ));
        }

        Ok(graph)
    }
}
