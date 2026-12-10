// Moved out of `shared/src/models/workflow/graph.rs` (its inline `mod tests`) to
// bring that file under the 250-line limit. Behavior-preserving: every
// assertion is carried over verbatim; the repeated `GraphNode::new(...)` /
// `GraphEdge::new(...)` boilerplate is now built by the local helpers, and the
// two multi-concern tests are split into one `#[test]` per concern.

use crate::models::graph::{ExecutionGraph, GraphEdge, GraphNode, NodeState};
use crate::models::operation::Operation;
use std::collections::HashMap;

/// Build a pending node with no labware or parameters.
fn node(id: &str, operation: Operation) -> GraphNode {
    GraphNode::new(id.to_string(), operation, vec![], HashMap::new())
}

/// Build a dependency edge with no shared labware.
fn edge(from: &str, to: &str) -> GraphEdge {
    GraphEdge::new(from.to_string(), to.to_string(), vec![])
}

/// Graph with `step1`/`step2` (entry points) both feeding `step3`.
fn fan_in_graph() -> ExecutionGraph {
    let mut graph = ExecutionGraph::new("test".to_string());
    graph.add_node(node("step1", Operation::Transfer));
    graph.add_node(node("step2", Operation::Seal));
    graph.add_node(node("step3", Operation::Read));
    graph.add_edge(edge("step1", "step3"));
    graph.add_edge(edge("step2", "step3"));
    graph
}

#[test]
fn test_node_state_transitions() {
    let mut node = node("test", Operation::Transfer);
    assert_eq!(node.state, NodeState::Pending);

    node.mark_ready();
    assert_eq!(node.state, NodeState::Ready);

    node.mark_running();
    assert_eq!(node.state, NodeState::Running);

    node.mark_completed();
    assert_eq!(node.state, NodeState::Completed);
}

#[test]
fn test_node_device_assignment() {
    let mut node = node("test", Operation::Seal);
    assert!(node.assigned_device.is_none());

    node.assign_device("device-1".to_string());
    assert_eq!(node.assigned_device, Some("device-1".to_string()));
}

#[test]
fn test_graph_add_nodes_and_edges() {
    let mut graph = ExecutionGraph::new("test-workflow".to_string());
    graph.add_node(GraphNode::new(
        "step1".to_string(),
        Operation::Transfer,
        vec!["plate-A".to_string()],
        HashMap::new(),
    ));
    graph.add_node(node("step2", Operation::Seal));
    graph.add_edge(GraphEdge::new(
        "step1".to_string(),
        "step2".to_string(),
        vec!["plate-A".to_string()],
    ));

    assert_eq!(graph.nodes.len(), 2);
    assert_eq!(graph.edges.len(), 1);
}

#[test]
fn test_get_dependencies() {
    let deps = fan_in_graph().get_dependencies("step3");

    assert_eq!(deps.len(), 2);
    assert!(deps.contains(&"step1".to_string()));
    assert!(deps.contains(&"step2".to_string()));
}

#[test]
fn test_dependencies_satisfied() {
    let mut graph = ExecutionGraph::new("test".to_string());
    let mut node1 = node("step1", Operation::Transfer);
    node1.mark_completed();

    graph.add_node(node1);
    graph.add_node(node("step2", Operation::Seal));
    graph.add_edge(edge("step1", "step2"));

    assert!(graph.dependencies_satisfied("step2"));
}

#[test]
fn test_cycle_detection_no_cycle() {
    let mut graph = ExecutionGraph::new("test".to_string());
    graph.add_node(node("step1", Operation::Transfer));
    graph.add_node(node("step2", Operation::Seal));
    graph.add_node(node("step3", Operation::Read));
    graph.add_edge(edge("step1", "step2"));
    graph.add_edge(edge("step2", "step3"));

    assert!(!graph.has_cycle());
}

#[test]
fn test_cycle_detection_with_cycle() {
    let mut graph = ExecutionGraph::new("test".to_string());
    graph.add_node(node("step1", Operation::Transfer));
    graph.add_node(node("step2", Operation::Seal));
    graph.add_edge(edge("step1", "step2"));
    graph.add_edge(edge("step2", "step1"));

    assert!(graph.has_cycle());
}

#[test]
fn test_get_entry_nodes() {
    let graph = fan_in_graph();
    let entry_nodes = graph.get_entry_nodes();

    assert_eq!(entry_nodes.len(), 2);
}

#[test]
fn node_state_display() {
    assert_eq!(NodeState::Pending.to_string(), "Pending");
    assert_eq!(NodeState::Ready.to_string(), "Ready");
    assert_eq!(NodeState::Running.to_string(), "Running");
    assert_eq!(NodeState::Completed.to_string(), "Completed");
    assert_eq!(NodeState::Failed.to_string(), "Failed");
}
