use crate::models::operation::Operation;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt;

/// State of a node in the execution graph
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeState {
    /// Node is waiting for dependencies
    Pending,
    /// Node's dependencies are satisfied, ready to execute
    Ready,
    /// Node is currently executing
    Running,
    /// Node completed successfully
    Completed,
    /// Node failed during execution
    Failed,
}

impl fmt::Display for NodeState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NodeState::Pending => write!(f, "Pending"),
            NodeState::Ready => write!(f, "Ready"),
            NodeState::Running => write!(f, "Running"),
            NodeState::Completed => write!(f, "Completed"),
            NodeState::Failed => write!(f, "Failed"),
        }
    }
}

/// A node in the execution graph
/// Represents a single operation to be executed on specific labware by an assigned device
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphNode {
    /// Unique identifier (from DSL step id)
    pub id: String,
    /// Operation to perform
    pub operation: Operation,
    /// Labware involved in this operation
    pub labware: Vec<String>,
    /// Device assigned to execute this operation (client_id)
    /// None if not yet assigned
    pub assigned_device: Option<String>,
    /// Current state of this node
    pub state: NodeState,
    /// Parameters for the operation
    pub parameters: HashMap<String, serde_json::Value>,
}

impl GraphNode {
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
            assigned_device: None,
            state: NodeState::Pending,
            parameters,
        }
    }

    /// Assign a device to this node
    pub fn assign_device(&mut self, device_id: String) {
        self.assigned_device = Some(device_id);
    }

    /// Mark node as ready to execute
    pub fn mark_ready(&mut self) {
        self.state = NodeState::Ready;
    }

    /// Mark node as running
    pub fn mark_running(&mut self) {
        self.state = NodeState::Running;
    }

    /// Mark node as completed
    pub fn mark_completed(&mut self) {
        self.state = NodeState::Completed;
    }

    /// Mark node as failed
    pub fn mark_failed(&mut self) {
        self.state = NodeState::Failed;
    }
}

/// An edge in the execution graph
/// Represents a dependency between two nodes based on labware usage
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphEdge {
    /// Node that must complete first
    pub from: String,
    /// Node that depends on `from`
    pub to: String,
    /// Labware that creates this dependency
    pub shared_labware: Vec<String>,
}

impl GraphEdge {
    pub fn new(from: String, to: String, shared_labware: Vec<String>) -> Self {
        Self {
            from,
            to,
            shared_labware,
        }
    }
}

/// Execution graph - a DAG representing workflow execution plan
/// Nodes are operations, edges are labware-based dependencies
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExecutionGraph {
    /// Name of the workflow
    pub name: String,
    /// All nodes in the graph
    pub nodes: HashMap<String, GraphNode>,
    /// All edges (dependencies) in the graph
    pub edges: Vec<GraphEdge>,
    /// Adjacency list: node_id -> list of node_ids that depend on it
    #[serde(skip)]
    adjacency: HashMap<String, Vec<String>>,
}

impl ExecutionGraph {
    pub fn new(name: String) -> Self {
        Self {
            name,
            nodes: HashMap::new(),
            edges: Vec::new(),
            adjacency: HashMap::new(),
        }
    }

    /// Add a node to the graph
    pub fn add_node(&mut self, node: GraphNode) {
        self.nodes.insert(node.id.clone(), node);
    }

    /// Add an edge to the graph
    pub fn add_edge(&mut self, edge: GraphEdge) {
        // Update adjacency list
        self.adjacency
            .entry(edge.from.clone())
            .or_default()
            .push(edge.to.clone());

        self.edges.push(edge);
    }

    /// Get all dependencies (predecessors) of a node
    pub fn get_dependencies(&self, node_id: &str) -> Vec<String> {
        self.edges
            .iter()
            .filter(|e| e.to == node_id)
            .map(|e| e.from.clone())
            .collect()
    }

    /// Get all dependents (successors) of a node
    pub fn get_dependents(&self, node_id: &str) -> Vec<String> {
        self.adjacency.get(node_id).cloned().unwrap_or_default()
    }

    /// Check if a node's dependencies are all satisfied
    pub fn dependencies_satisfied(&self, node_id: &str) -> bool {
        let deps = self.get_dependencies(node_id);
        deps.iter().all(|dep_id| {
            self.nodes
                .get(dep_id)
                .map(|n| n.state == NodeState::Completed)
                .unwrap_or(false)
        })
    }

    /// Get all nodes that are ready to execute
    pub fn get_ready_nodes(&self) -> Vec<&GraphNode> {
        self.nodes
            .values()
            .filter(|n| n.state == NodeState::Pending && self.dependencies_satisfied(&n.id))
            .collect()
    }

    /// Detect cycles in the graph using DFS
    pub fn has_cycle(&self) -> bool {
        let mut visited = HashSet::new();
        let mut rec_stack = HashSet::new();

        for node_id in self.nodes.keys() {
            if !visited.contains(node_id)
                && self.has_cycle_util(node_id, &mut visited, &mut rec_stack)
            {
                return true;
            }
        }
        false
    }

    fn has_cycle_util(
        &self,
        node_id: &str,
        visited: &mut HashSet<String>,
        rec_stack: &mut HashSet<String>,
    ) -> bool {
        visited.insert(node_id.to_string());
        rec_stack.insert(node_id.to_string());

        // Check all neighbors
        if let Some(neighbors) = self.adjacency.get(node_id) {
            for neighbor in neighbors {
                if !visited.contains(neighbor) {
                    if self.has_cycle_util(neighbor, visited, rec_stack) {
                        return true;
                    }
                } else if rec_stack.contains(neighbor) {
                    return true; // Back edge found = cycle
                }
            }
        }

        rec_stack.remove(node_id);
        false
    }

    /// Get nodes with no dependencies (entry points)
    pub fn get_entry_nodes(&self) -> Vec<&GraphNode> {
        self.nodes
            .values()
            .filter(|n| self.get_dependencies(&n.id).is_empty())
            .collect()
    }

    /// Rebuild adjacency list after deserialization
    pub fn rebuild_adjacency(&mut self) {
        self.adjacency.clear();
        for edge in &self.edges {
            self.adjacency
                .entry(edge.from.clone())
                .or_default()
                .push(edge.to.clone());
        }
    }
}
