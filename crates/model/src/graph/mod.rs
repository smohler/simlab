use crate::parameters::Parameters;
use std::collections::HashMap;

#[cfg(feature = "profiling")]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(feature = "profiling")]
use std::time::Instant;

#[cfg(feature = "profiling")]
static EDGE_WEIGHT_CALLS: AtomicU64 = AtomicU64::new(0);
#[cfg(feature = "profiling")]
static EDGE_WEIGHT_NS: AtomicU64 = AtomicU64::new(0);

mod carriers;
mod cells;
mod classes;
mod copies;
mod duration;
pub mod lab;
mod layout;
pub mod ops;
pub mod traits;

use layout::{assign_traits, edge_weight, simple_nodes};

pub use traits::{
    DEFAULT_PROCESSING_TYPES, MEASUREMENT_TRAITS, NODE_TYPE_COUNT, SINGLE_SHORT_TRAITS, STORAGE_TRAITS, TRASH_TRAITS,
    MIX_CLASSES, default_node_types, every_class,
};
pub use traits::{NodeCapacity, NodeDuration, NodeRole, NodeTraits};
pub use carriers::CarrierPool;
pub use lab::LabInfo;
pub use ops::{Crew, Hotel, NodeOps};
pub use classes::{NO_MEASUREMENT, NO_TRASH, has_trash, held_classes};

/// A single instrument node in the lab graph.
///
/// `name` and `processing` are `None` on every statistical facility and `Some` on every
/// node of a declared lab (`--lab`, see `lab.rs`), and serialize only when present, so a
/// statistical graph's JSON is unchanged. `processing` is the instrument's OWN duration;
/// `None` means "draw from this node's trait bin", which is what `duration.rs` does.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Node {
    pub id: usize,
    pub bench: usize,
    pub traits: NodeTraits,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub processing: Option<crate::distributions::TimingDistribution>,
    /// Its type within its class ("Incubator"; a Cytomat is one, and is its `name`), when the lab gives it one ([`Node::serves`]).
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub instrument_type: Option<String>,
    /// How it operates: its own hours and the rest of `ops.rs` (issues #25-#29).
    #[serde(skip_serializing_if = "NodeOps::is_default")]
    pub ops: NodeOps,
}

impl Node {
    /// A statistical node: no name, timed by its trait bin.
    pub const fn new(id: usize, bench: usize, traits: NodeTraits) -> Self {
        Self { id, bench, traits, name: None, processing: None, instrument_type: None, ops: NodeOps { hours: None, finish_in_hours: false, fail_rate: None, mtbf: None, repair: None, setup: None, batch: None, batch_wait: None, load: 0.0, unload: 0.0, zone: None, copy: None, holds: None, stack: None, hotel: None } }
    }

    /// May a step of this node's class that names `wanted` run here? A step that names no type
    /// runs on any instrument of its class, and an instrument of no type serves any step of it.
    /// Types are compared as a person reads them ([`same_type`]): case and outer spaces do not count.
    pub fn serves(&self, wanted: Option<&str>) -> bool {
        match (self.instrument_type.as_deref(), wanted) {
            (Some(own), Some(wanted)) => same_type(own, wanted),
            _ => true,
        }
    }
}

/// Are these two spellings of one instrument type?
pub fn same_type(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// Weighted edge between two nodes.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub weight: f64,
}

/// The full lab bench graph.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    #[serde(skip)]
    trait_index: HashMap<NodeTraits, Vec<usize>>,
    #[serde(skip)]
    edge_weight_cache: HashMap<(usize, usize), f64>,
    /// The declared lab's own names, when this graph is one (`--lab`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lab: Option<LabInfo>,
}

impl Graph {
    /// Build a lab graph from simulation parameters.
    pub fn build(params: &Parameters) -> Self {
        Self::from_nodes(Self::create_nodes(params), params)
    }

    /// Edges, indexes and caches for a node set. The one place a `Graph` is assembled:
    /// `build`, `simple` and `lab::from_lab` differ only in the nodes they hand it.
    fn from_nodes(nodes: Vec<Node>, params: &Parameters) -> Self {
        let edges = Self::create_edges(&nodes, params);
        let trait_index = Self::build_trait_index(&nodes);
        let edge_weight_cache = Self::build_edge_weight_cache(&edges);
        Self { nodes, edges, trait_index, edge_weight_cache, lab: None }
    }

    fn build_edge_weight_cache(edges: &[Edge]) -> HashMap<(usize, usize), f64> {
        let mut cache = HashMap::with_capacity(edges.len() * 2);
        for edge in edges {
            // Store both directions for undirected graph
            cache.insert((edge.from, edge.to), edge.weight);
            cache.insert((edge.to, edge.from), edge.weight);
        }
        cache
    }

    fn build_trait_index(nodes: &[Node]) -> HashMap<NodeTraits, Vec<usize>> {
        let mut index: HashMap<NodeTraits, Vec<usize>> = HashMap::new();
        for node in nodes {
            index.entry(node.traits).or_default().push(node.id);
        }
        index
    }

    fn create_nodes(params: &Parameters) -> Vec<Node> {
        let total = params.bpa_num * params.ipb_num;
        let node_types = params.node_types();
        let mut nodes: Vec<Node> = (0..total)
            .map(|id| {
                let bench = id / params.ipb_num;
                let pos = id % params.ipb_num;
                let traits = assign_traits(pos, params, bench, &node_types);
                Node::new(id, bench, traits)
            })
            .collect();
        layout::ensure_essentials(&mut nodes);
        nodes
    }

    fn create_edges(nodes: &[Node], params: &Parameters) -> Vec<Edge> {
        // Pre-allocate: fully connected graph has n*(n-1)/2 edges
        let n = nodes.len();
        let capacity = n * (n - 1) / 2;
        let mut edges = Vec::with_capacity(capacity);

        for a in nodes {
            for b in nodes {
                if a.id >= b.id {
                    continue;
                }
                let weight = edge_weight(a, b, params);
                edges.push(Edge {
                    from: a.id,
                    to: b.id,
                    weight,
                });
            }
        }
        edges
    }

    pub fn nodes_of_traits(&self, traits: NodeTraits) -> Vec<&Node> {
        // Use cached index for O(1) lookup instead of O(n) scan
        self.trait_index
            .get(&traits)
            .map(|ids| ids.iter().map(|&id| &self.nodes[id]).collect())
            .unwrap_or_default()
    }

    /// A minimal one-bench lab: one instrument per class of `Parameters::node_types` (storage,
    /// Single/Long, Multi/Short, Multi/Long, trash, and Single/Short when its share is above 0).
    pub fn simple(params: &Parameters) -> Self {
        Self::from_nodes(simple_nodes(params), params)
    }

    pub fn edge_weight(&self, from: usize, to: usize) -> f64 {
        #[cfg(feature = "profiling")]
        let start = Instant::now();

        // Validate nodes exist
        if from >= self.nodes.len() || to >= self.nodes.len() {
            return 0.0;
        }

        // Use O(1) HashMap lookup instead of O(E) linear scan
        let result = self
            .edge_weight_cache
            .get(&(from, to))
            .copied()
            .unwrap_or(0.0);

        #[cfg(feature = "profiling")]
        {
            EDGE_WEIGHT_CALLS.fetch_add(1, Ordering::Relaxed);
            EDGE_WEIGHT_NS.fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
        }

        result
    }
}

#[cfg(feature = "profiling")]
pub fn print_graph_profile() {
    let ew_calls = EDGE_WEIGHT_CALLS.load(Ordering::Relaxed);
    let ew_ns = EDGE_WEIGHT_NS.load(Ordering::Relaxed);

    eprintln!("\n=== Graph Profiling ===");
    if ew_calls > 0 {
        eprintln!(
            "edge_weight: {} calls, {:.2} µs total, {:.2} ns/call",
            ew_calls,
            ew_ns as f64 / 1000.0,
            ew_ns as f64 / ew_calls as f64
        );
    }
}

#[cfg(test)]
mod tests;
