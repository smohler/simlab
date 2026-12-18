//! A generated step on a lab that declares types names one (#60).
//!
//! A generated plan names a CLASS for each step and no type ([`super::draw`]: a plan is a
//! function of the parameters and the seed only). On a lab whose instruments state types, an
//! untyped step could run on ANY instrument of its class, at that instrument's own speed: a
//! 30-minute Single/Long incubation ran in 6 minutes on a plate reader, and every rule comparison
//! on such a lab rewarded routing to the wrong kind of instrument.
//!
//! So when a run starts (`engine::core::Setup::new`), each processing and measurement step of a
//! generated plan takes the type of one instrument of its class, drawn uniformly, from its own
//! salted stream. Each type then receives the class's work in proportion to its instruments;
//! every rule run on the same seed meets the same types; a step that draws an instrument with no
//! type stays untyped (it may run anywhere in its class, as before); and a lab that types nothing
//! draws nothing and runs exactly as it did.

use crate::graph::Graph;
use crate::paths::dag::ExperimentDag;
use rand::Rng;

/// Salt for the type stream, so naming types never moves a draw of any other stream.
pub const TYPE_SEED_SALT: u64 = 0x54_59_50_45_53_00; // "TYPES"

/// Does any instrument of `graph` state a type? Only then does a run draw types.
pub fn has_types(graph: &Graph) -> bool {
    graph.nodes.iter().any(|n| n.instrument_type.is_some())
}

/// `dag` with a type for each of its generated processing and measurement steps that has none,
/// or `None` when nothing changes: a file's plan (it names what it means), or classes whose
/// instruments state no type. Retrieval and return are storage, and stay as they are.
pub fn name_types(dag: &ExperimentDag, graph: &Graph, rng: &mut impl Rng) -> Option<ExperimentDag> {
    if !dag.drawn || dag.steps.len() < 3 {
        return None;
    }
    let mut out = dag.clone();
    let last = out.steps.len() - 1;
    let mut named = false;
    for step in out.steps[1..last].iter_mut().filter(|s| s.instrument_type.is_none()) {
        let pool = graph.nodes_of_traits(step.kind);
        if pool.iter().any(|n| n.instrument_type.is_some()) {
            step.instrument_type = pool[rng.gen_range(0..pool.len())].instrument_type.clone();
            named |= step.instrument_type.is_some();
        }
    }
    named.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parameters::Parameters;
    use rand::SeedableRng;

    fn graph(long: &str) -> Graph {
        let text = format!("[[bench]]\nname = \"B\"\ninstruments = [{{ name = \"S\", capacity = \"single\", duration = \"short\" }}, {long}, {{ name = \"T\", capacity = \"trash\" }}]");
        let m = lab_manifest::parse(&text).expect("test manifest");
        let mut p = Parameters::default();
        crate::graph::lab::apply(&mut p, &m);
        Graph::from_lab(&m, &p).expect("test lab")
    }

    fn drawn() -> ExperimentDag {
        let p = Parameters { total_experiments: 1, samples_max: 3, steps_max: 4, class_mix: [1.0, 0.0, 0.0], ..Default::default() };
        let e = crate::demand::generate(&p, 5);
        (*e[0].dag.clone().expect("a drawn plan")).clone()
    }

    /// Every generated round and measurement names a type the lab holds in its class; storage stays untyped.
    #[test]
    fn a_generated_step_on_a_typed_lab_names_a_type_of_its_class() {
        let g = graph("{ name = \"I\", type = \"Incubator\", capacity = \"single\", duration = \"long\" }, { name = \"R\", type = \"Reader\", capacity = \"single\", duration = \"long\" }");
        let dag = drawn();
        let named = name_types(&dag, &g, &mut rand::rngs::StdRng::seed_from_u64(1)).expect("the lab types its class");
        let last = named.steps.len() - 1;
        assert!(named.steps[1..last].iter().all(|s| matches!(s.instrument_type.as_deref(), Some("Incubator" | "Reader"))), "{:?}", named.steps);
        assert!(named.steps[0].instrument_type.is_none() && named.steps[last].instrument_type.is_none());
    }

    /// A lab that types nothing changes nothing.
    #[test]
    fn an_untyped_lab_names_no_type() {
        let g = graph("{ name = \"I\", capacity = \"single\", duration = \"long\" }");
        assert!(!has_types(&g));
        assert!(name_types(&drawn(), &g, &mut rand::rngs::StdRng::seed_from_u64(1)).is_none());
    }

    /// Types are drawn in proportion to the instruments that state them: three readers to one incubator.
    #[test]
    fn types_are_drawn_in_proportion_to_their_instruments() {
        let r = |i| format!("{{ name = \"R{i}\", type = \"Reader\", capacity = \"single\", duration = \"long\" }}");
        let g = graph(&format!("{{ name = \"I\", type = \"Incubator\", capacity = \"single\", duration = \"long\" }}, {}, {}, {}", r(1), r(2), r(3)));
        let mut rng = rand::rngs::StdRng::seed_from_u64(9);
        let (mut readers, mut all) = (0usize, 0usize);
        for _ in 0..400 {
            let named = name_types(&drawn(), &g, &mut rng).expect("typed");
            let types: Vec<_> = named.steps[1..named.steps.len() - 1].iter().map(|s| s.instrument_type.clone()).collect();
            readers += types.iter().filter(|t| t.as_deref() == Some("Reader")).count();
            all += types.len();
        }
        let share = readers as f64 / all as f64;
        assert!((0.70..0.80).contains(&share), "reader share {share}");
    }
}
