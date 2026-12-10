//! How long a visit to a node takes — the ONE place the walk asks.
//!
//! A statistical facility times every node by its trait bin (`NodeTraits::
//! sample_processing_time`, i.e. `single_short_time` and friends). A declared lab
//! (`--lab`) times each instrument by its own `processing`. The six draw sites in
//! `paths/` used to call the bin directly — `STORAGE_TRAITS.sample_processing_time` and
//! the like — which made a per-instrument time impossible to express; they ask the graph
//! for the node instead.
//!
//! On a statistical graph every `processing` is `None`, so each call makes exactly the
//! draw it replaced and consumes the rng exactly as it did: no recorded value moves.

use rand::Rng;

use super::Graph;
use crate::parameters::Parameters;

impl Graph {
    /// One draw of how long `node` takes.
    pub fn sample_duration(&self, node: usize, params: &Parameters, rng: &mut impl Rng) -> f64 {
        let n = &self.nodes[node];
        match &n.processing {
            Some(own) => own.sample(rng),
            None => n.traits.sample_processing_time(params, rng),
        }
    }
}
