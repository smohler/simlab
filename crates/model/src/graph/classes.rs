//! Which instrument classes a facility holds: what a run is refused for lacking.
//!
//! A generated plan is drawn from the parameters and the seed alone (`paths::plan::draw`), so
//! nothing about the facility reaches the work; `labweek::check_classes` compares the two.

use super::{Graph, MEASUREMENT_TRAITS, MIX_CLASSES, Node, TRASH_TRAITS};
use crate::parameters::Parameters;

/// Why a facility with no trash instrument is refused, on every route.
pub const NO_TRASH: &str = "the lab has no trash instrument; every lab needs one, even when nothing is discarded (add one, e.g. { name = \"Bin\", capacity = \"trash\" })";

/// Why a lab with no measurement station is refused a GENERATED week, which measures every
/// experiment. An experiment file needs one only for an entry that is measured, and is refused
/// by that entry instead (`protocol::scenario`). Every remedy is named, `[lab] measure` among them
/// (#138: a lab of readers that named none was told only to add a Single/Long).
pub const NO_MEASUREMENT: &str = "the lab has no single/long instrument, where a generated experiment is measured unless the lab names the types that measure (add one, name them in its [lab] table, e.g. measure = [\"Plate reader\"], or give an experiment file whose entries say \"measure\": [])";

/// Whether the random layout holds a trash instrument, without building edges: exactly what
/// `Graph::build(params)` holds (`build_matches_the_parameters` pins the two together).
pub fn has_trash(params: &Parameters) -> bool {
    trash(&Graph::create_nodes(params))
}

/// Which of the four weighted classes (Single/Long, Multi/Short, Multi/Long, Single/Short, the
/// order of `Parameters::class_mix`) the random layout holds an instrument of, without building edges.
pub fn held_classes(params: &Parameters) -> [bool; 4] {
    held(&Graph::create_nodes(params))
}

impl Graph {
    /// Which of the four weighted classes this facility holds an instrument of.
    pub fn held_classes(&self) -> [bool; 4] {
        held(&self.nodes)
    }

    /// Whether this facility holds a measurement station: an instrument of a type its lab names
    /// to measure (`[lab] measure`), else a Single/Long one. What generated work needs.
    pub fn measures(&self) -> bool {
        !self.measuring().is_empty() || (self.measure_types().is_empty() && self.nodes.iter().any(|n| n.traits == MEASUREMENT_TRAITS))
    }

    /// The types the lab names to measure (`[lab] measure`); empty on a lab that names none and on
    /// the random layout.
    pub fn measure_types(&self) -> &[String] {
        self.lab.as_ref().map_or(&[], |l| l.measure.as_slice())
    }

    /// The single and multi instruments of a type the lab names to measure, in node order; empty
    /// when it names none.
    pub fn measuring(&self) -> Vec<&Node> {
        let named = self.measure_types();
        let of = |t: &str| named.iter().any(|m| super::same_type(m, t));
        let works = |n: &&Node| matches!(n.traits.capacity, super::NodeCapacity::SingleSample | super::NodeCapacity::MultiSample);
        self.nodes.iter().filter(works).filter(|n| n.instrument_type.as_deref().is_some_and(of)).collect()
    }

    /// Whether this facility (a declared lab's or the random layout's) holds a trash instrument.
    pub fn has_trash(&self) -> bool {
        trash(&self.nodes)
    }
}

fn held(nodes: &[Node]) -> [bool; 4] {
    MIX_CLASSES.map(|t| nodes.iter().any(|n| n.traits == t))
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
        let none = Parameters { node_type_ratios: [0.4, 0.2, 0.2, 0.2, 0.0, 0.0], ..Default::default() };
        assert!(!has_trash(&none) && !Graph::build(&none).has_trash());
    }
}
