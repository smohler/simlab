//! A declared lab's whole run inputs: validate, write the lab onto the parameters, build its
//! graph, refuse a `class_mix` weight the lab cannot serve, generate demand from the parameters.
//!
//! Moved here from `graph/lab.rs` (crates phase 1, behaviour-preserving) because a facility must
//! not depend on its workload: `scenario` is the only function that needed `demand` and the
//! `inputs` check, and `graph` is to sit below both.

use lab_manifest::Manifest;

use crate::demand::DemandEvent;
use crate::graph::Graph;
use crate::parameters::Parameters;

/// A whole run's inputs for a lab that arrived as DATA rather than as a file — the web
/// editor's manifest, through WASM or `/api/simulate`. The same steps the CLI takes in
/// `params.rs` + `simulate.rs`, in one place so the two web routes cannot drift apart:
/// validate, write the lab onto the parameters, build its graph, and generate demand whose
/// plans are the parameters' own (`demand::generate`).
///
/// `Parameters::validate` is NOT called: every check it makes is about the random layout
/// (`node_type_ratios` against `ipb_num`), which a declared lab replaces.
///
/// `fit_to_lab` is gone (rebuild slice 4). It zeroed every generated step's duration so lab
/// instruments drew their own, and moved a step off a class the lab lacked. A plan names only
/// the classes `class_mix` weights, which `check_classes` refuses by name when the lab lacks one, and each drawn figure scales a fresh draw of
/// the serving instrument's own time at the visit (`Graph::served_on`), so a declared
/// distribution is what the instrument runs.
pub fn scenario(m: &Manifest, params: &mut Parameters, seed: u64) -> Result<(Graph, Vec<DemandEvent>), String> {
    lab_manifest::validate(m).map_err(|e| e.to_string())?;
    crate::graph::lab::apply(params, m);
    params.check_sizes()?;
    crate::inputs::check_week(&params.scheduler_type, params)?;
    let graph = Graph::from_lab(m, params)?;
    check_classes(params, &graph)?;
    let events = crate::demand::generate(params, seed);
    Ok((graph, events))
}

/// Refuse by name a facility that cannot do the work the parameters ask for: every class
/// `class_mix` weights above 0 needs at least one instrument, or a step drawn for it would have
/// nowhere to run (the engine panics in routing). Both remedies are named. A facility with no
/// trash instrument is refused too, and one with no measurement station: every generated
/// experiment is measured, whatever `class_mix` weights. Called on every route
/// that generates a week; a sweep skips the point it refuses and says so.
pub fn check_classes(params: &Parameters, graph: &Graph) -> Result<(), String> {
    if !graph.has_trash() {
        return Err(crate::graph::NO_TRASH.into());
    }
    if !graph.measures() {
        return Err(crate::graph::NO_MEASUREMENT.into());
    }
    let remedy = if graph.lab.is_some() { ADD_ONE } else { GIVE_A_SHARE };
    refuse_missing(params, graph.held_classes(), remedy)
}

/// `check_classes` for the random layout, before (or without) building the graph.
pub fn check_layout(params: &Parameters) -> Result<(), String> {
    params.check_layout_size()?;
    let total = params.bpa_num * params.ipb_num;
    if total < 2 {
        return Err(format!(
            "a facility of {total} instrument cannot hold both storage and measurement; \
             raise bpa_num * ipb_num to at least 2"
        ));
    }
    if !crate::graph::has_trash(params) {
        return Err(crate::graph::NO_TRASH.into());
    }
    refuse_missing(params, crate::graph::held_classes(params), GIVE_A_SHARE)
}

/// How a declared lab gains a class: an instrument of it.
const ADD_ONE: &str = "add a {name} instrument";

/// How the random layout gains a class: a share of the instrument mix, the only setting that
/// lays one out there.
const GIVE_A_SHARE: &str = "give {name} a share of the instrument mix (node_type_ratios)";

fn refuse_missing(params: &Parameters, held: [bool; 4], remedy: &str) -> Result<(), String> {
    for (i, name) in crate::parameters::CLASS_MIX_NAMES.iter().enumerate() {
        if params.class_mix[i] > 0.0 && !held[i] {
            return Err(format!(
                "the lab has no {name} instrument, but the step mix (class_mix) gives it weight {}; \
                 {} or set that weight to 0",
                params.class_mix[i],
                remedy.replace("{name}", name)
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(text: &str) -> Manifest {
        lab_manifest::parse(text).expect("test manifest is valid")
    }

    /// The refusal names the class and both remedies, and a zero weight lifts it.
    #[test]
    fn a_class_the_mix_weights_but_the_lab_lacks_is_refused_by_name() {
        let two = manifest("[[bench]]\nname = \"B\"\ninstruments = [{ name = \"h\", capacity = \"storage\" }, \
            { name = \"r\", capacity = \"single\", duration = \"long\" }, { name = \"b\", capacity = \"trash\" }]");
        let mut p = Parameters::default();
        let e = scenario(&two, &mut p, 4).expect_err("default mix weights Multi/Short");
        assert!(e.contains("Multi/Short") && e.contains("add a") && e.contains("weight to 0"), "{e}");
        let mut p = Parameters { class_mix: [1.0, 0.0, 0.0, 0.0], ..Default::default() };
        assert!(scenario(&two, &mut p, 4).is_ok());
    }

    /// A lab of one hotel and one reader holds neither Multi class: with `class_mix` weighting
    /// them at 0 every generated step names a class the lab has. (The plan never looks at the
    /// lab: a positive weight on an absent class is refused by name.) Replaces `fit_to_lab`'s
    /// remap test (rebuild slice 4).
    #[test]
    fn a_plan_drawn_for_a_lab_names_only_classes_it_holds() {
        let two = manifest("[[bench]]\nname = \"B\"\ninstruments = [{ name = \"h\", capacity = \"storage\" }, \
            { name = \"r\", capacity = \"single\", duration = \"long\" }, { name = \"b\", capacity = \"trash\" }]");
        let mut p = Parameters { total_experiments: 40, samples_max: 3, steps_max: 4, class_mix: [1.0, 0.0, 0.0, 0.0], ..Default::default() };
        let (g, events) = scenario(&two, &mut p, 4).expect("a walkable lab");
        for e in &events {
            let d = e.dag.as_ref().expect("a plan");
            assert!(d.drawn);
            assert!(d.steps.iter().all(|s| !g.nodes_of_traits(s.kind).is_empty()), "{:?}", d.steps);
        }
    }

    /// A lab whose only reader is Single/Short and that names no measuring type is refused a
    /// generated week with every remedy named, `[lab] measure` among them; naming it runs.
    #[test]
    fn a_lab_that_cannot_measure_is_told_it_may_name_its_measuring_types() {
        let readers = |head: &str| manifest(&format!("{head}[[bench]]\nname = \"B\"\ninstruments = [{{ name = \"h\", capacity = \"storage\" }}, \
            {{ name = \"r\", type = \"Plate reader\", capacity = \"single\", duration = \"short\" }}, {{ name = \"k\", capacity = \"multi\", duration = \"long\" }}, {{ name = \"b\", capacity = \"trash\" }}]"));
        let mut p = Parameters { class_mix: [0.0, 0.0, 1.0, 0.0], ..Default::default() };
        let e = scenario(&readers(""), &mut p, 4).expect_err("nothing measures");
        assert!(e.contains("no single/long instrument") && e.contains("[lab] table") && e.contains("measure = [\"Plate reader\"]") && e.contains("\"measure\": []"), "{e}");
        let mut p = Parameters { class_mix: [0.0, 0.0, 1.0, 0.0], ..Default::default() };
        assert!(scenario(&readers("[lab]\nmeasure = [\"Plate reader\"]\n"), &mut p, 4).is_ok());
    }

    /// The random layout gains a class through its share of the instrument mix, never by adding
    /// an instrument, so its refusal names that remedy; a Single/Short share lifts it.
    #[test]
    fn the_random_layout_names_the_share_that_gains_single_short() {
        let mut p = Parameters { class_mix: [1.0, 1.0, 1.0, 1.0], ..Default::default() };
        let e = check_layout(&p).expect_err("the default layout holds no Single/Short");
        assert!(e.contains("give Single/Short a share of the instrument mix (node_type_ratios)") && !e.contains("add a"), "{e}");
        assert_eq!(check_classes(&p, &Graph::build(&p)), Err(e));
        p.node_type_ratios = [0.2, 0.2, 0.2, 0.2, 0.1, 0.1];
        assert_eq!(check_layout(&p), Ok(()));
        assert_eq!(check_classes(&p, &Graph::build(&p)), Ok(()));
    }

    #[test]
    fn a_layout_too_small_for_storage_and_measurement_is_refused_not_built() {
        let p = Parameters { bpa_num: 1, ipb_num: 1, ..Default::default() };
        let e = check_layout(&p).unwrap_err();
        assert!(e.contains("at least 2"), "{e}");
    }
}
