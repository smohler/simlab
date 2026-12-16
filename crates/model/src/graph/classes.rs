//! Which instrument classes a facility holds: what a run is refused for lacking.
//!
//! A generated plan is drawn from the parameters and the seed alone (`paths::plan::draw`), so
//! nothing about the facility reaches the work; `labweek::check_classes` compares the two.

use super::{DEFAULT_PROCESSING_TYPES, Graph, MEASUREMENT_TRAITS, Node, TRASH_TRAITS};
use crate::parameters::Parameters;

/// Why a facility with no trash instrument is refused, on every route.
pub const NO_TRASH: &str = "the lab has no trash instrument; every lab needs one, even when nothing is discarded (add one, e.g. { name = \"Bin\", capacity = \"trash\" })";

/// Why a lab with no measurement station is refused a GENERATED week, which measures every
/// experiment. An experiment file needs one only for an entry that is measured, and is refused
/// by that entry instead (`protocol::scenario`).
pub const NO_MEASUREMENT: &str = "the lab has no single/long instrument; every generated experiment is measured at one (add one, or give an experiment file whose entries say \"measure\": [])";

/// Whether the random layout holds a trash instrument, without building edges: exactly what
/// `Graph::build(params)` holds (`build_matches_the_parameters` pins the two together).
pub fn has_trash(params: &Parameters) -> bool {
    trash(&Graph::create_nodes(params))
}

/// Which of the three weighted classes (Single/Long, Multi/Short, Multi/Long, the order of
/// `Parameters::class_mix`) the random layout holds an instrument of, without building edges.
pub fn held_classes(params: &Parameters) -> [bool; 3] {
    held(&Graph::create_nodes(params))
}

impl Graph {
    /// Which of the three weighted classes this facility holds an instrument of.
    pub fn held_classes(&self) -> [bool; 3] {
        held(&self.nodes)
    }

    /// Whether this facility holds a measurement station (Single/Long): what measured work needs.
    pub fn measures(&self) -> bool {
        self.nodes.iter().any(|n| n.traits == MEASUREMENT_TRAITS)
    }

    /// Whether this facility (a declared lab's or the random layout's) holds a trash instrument.
    pub fn has_trash(&self) -> bool {
        trash(&self.nodes)
    }
}

fn held(nodes: &[Node]) -> [bool; 3] {
    let has = |t| nodes.iter().any(|n| n.traits == t);
    [has(MEASUREMENT_TRAITS), has(DEFAULT_PROCESSING_TYPES[0]), has(DEFAULT_PROCESSING_TYPES[1])]
}

fn trash(nodes: &[Node]) -> bool {
    nodes.iter().any(|n| n.traits == TRASH_TRAITS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_matches_the_parameters() {
        for (bpa, ipb, dist) in [(10, 10, 0.0), (3, 6, 1.0), (12, 18, 0.5), (2, 2, 0.3)] {
            let p = Parameters { bpa_num: bpa, ipb_num: ipb, dist_balance: dist, ..Default::default() };
            assert_eq!(has_trash(&p), Graph::build(&p).has_trash(), "{bpa}x{ipb} at {dist}");
        }
        let none = Parameters { node_type_ratios: [0.4, 0.2, 0.2, 0.2, 0.0], ..Default::default() };
        assert!(!has_trash(&none) && !Graph::build(&none).has_trash());
    }
}
