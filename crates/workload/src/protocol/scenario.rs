//! A submitted file as a whole run's inputs, for the two web routes (WASM
//! `simulate_experiments` and `POST /api/simulate` with `experiments`), so they cannot run one
//! file two ways. The CLI's `--experiments` takes the same steps in `simulate.rs`.
//!
//! One thing is checked here that the CLI leaves to the walk: every declared step names a
//! class the facility HOLDS, and the facility has a trash instrument. A step on a class the lab lacks finds no node and panicked the
//! scheduler (`no nodes of traits`) — on a page that is a dead tab, not a message, and a
//! file is exactly where a lab without Multi/Long meets a step that asks for one. Checked
//! on the `Submission`, before `finalize` sorts by arrival, so the message counts experiments
//! and steps the way the file does.

use super::{Submission, class_label, from_submission, kind_from_name, parse};
use crate::demand::DemandEvent;
use crate::graph::{self, Graph, MEASUREMENT_TRAITS, NodeTraits};
use crate::parameters::Parameters;
use lab_manifest::Manifest;

/// The facility (the declared lab when given, else the random layout) and the file's events.
pub fn scenario(params: &mut Parameters, text: &str, lab: Option<&Manifest>, seed: u64) -> Result<(Graph, Vec<DemandEvent>), String> {
    let graph = facility(params, lab)?;
    let events = events_for(text, params, &graph, seed)?;
    Ok((graph, events))
}

/// A file's events for a facility that is already built: the CLI's `--experiments`, which
/// builds its facility (random, or `--lab`) before it reads the file. The same class check as
/// [`scenario`], so a step on a class the lab lacks is refused by name on both front ends
/// instead of panicking the scheduler.
pub fn events_for(text: &str, params: &Parameters, graph: &Graph, seed: u64) -> Result<Vec<DemandEvent>, String> {
    let sub = parse(text)?;
    held(&sub, graph)?;
    from_submission(sub, params, seed)
}

/// The random layout is checked as `simulate` checks it; a declared lab replaces every field
/// that check reads, so it is checked as `labweek::scenario` checks one instead. Either way the
/// ceilings on the generated work (`total_experiments`, `samples_max`, `steps_max`) are not
/// checked: the file replaces them, and its own ceilings apply (issue #62).
fn facility(params: &mut Parameters, lab: Option<&Manifest>) -> Result<Graph, String> {
    let Some(m) = lab else {
        params.validate_for_file()?;
        return Ok(Graph::build(params));
    };
    lab_manifest::validate(m).map_err(|e| e.to_string())?;
    graph::lab::apply(params, m);
    params.check_frame()?;
    Graph::from_lab(m, params)
}

fn held(sub: &Submission, graph: &Graph) -> Result<(), String> {
    if !graph.has_trash() {
        return Err(graph::NO_TRASH.into());
    }
    for (i, p) in sub.experiments.iter().enumerate() {
        protocol(p, graph).map_err(|why| format!("experiment {i}: {why}"))?;
    }
    Ok(())
}

/// One experiment's zone, steps and measurement, and those of the work its steps spawn.
fn protocol(p: &super::Protocol, graph: &Graph) -> Result<(), String> {
    let zone = p.zone.as_deref();
    zoned(graph, zone)?;
    placeable(p, graph)?;
    for (j, s) in p.steps.iter().enumerate() {
        if let Some(child) = &s.spawns {
            protocol(child, graph).map_err(|why| format!("step {j} spawns: {why}"))?;
        }
        let Ok(kind) = kind_from_name(&s.kind) else { continue }; // refused by name later
        needed(graph, (kind, zone), s.instrument_type.as_deref()).map_err(|why| format!("step {j} {why}"))?;
    }
    if !measures(p) {
        return Ok(());
    }
    needed(graph, (MEASUREMENT_TRAITS, zone), p.measure_type.as_deref()).map_err(|why| format!("the measurement {why}"))
}

/// Whether an entry is measured at all, as `ExperimentDag::measured` decides it: `"measure": []`,
/// or every plate trashed, has no measurement stage, and needs no instrument to measure on. This
/// is the only place a declared lab with no Single/Long is refused for an experiment file.
fn measures(p: &super::Protocol) -> bool {
    let trash = p.trash.as_deref().unwrap_or_default();
    let all_trashed = (0..p.samples).all(|s| u16::try_from(s).is_ok_and(|s| trash.contains(&s)));
    !(p.measure.as_ref().is_some_and(Vec::is_empty) || all_trashed)
}

/// A zone the file names is one of the lab's (issue #30).
fn zoned(graph: &Graph, zone: Option<&str>) -> Result<(), String> {
    let Some(z) = zone else { return Ok(()) };
    let mut zones: Vec<&str> = graph.nodes.iter().filter_map(|n| n.ops.zone.as_deref()).collect();
    zones.sort_unstable();
    zones.dedup();
    if zones.contains(&z) {
        return Ok(());
    }
    Err(format!("names zone \"{z}\", and this lab's zones are {}", if zones.is_empty() { "none".into() } else { zones.join(", ") }))
}

/// A zone built more than once (`[[zone]] copies`) holds, in its copies, an instrument the
/// experiment uses: one of its steps, its measurement, or its storage. The run's rule places it
/// in a copy by routing the first of those (the engine's `cells`), so with none there is
/// nothing to route.
fn placeable(p: &super::Protocol, graph: &Graph) -> Result<(), String> {
    let Some(z) = p.zone.as_deref() else { return Ok(()) };
    let copied: Vec<&graph::Node> = graph.nodes.iter().filter(|n| n.ops.copy.is_some() && n.ops.zone.as_deref() == Some(z)).collect();
    if copied.is_empty() {
        return Ok(());
    }
    let steps = p.steps.iter().filter_map(|s| Some((kind_from_name(&s.kind).ok()?, s.instrument_type.as_deref())));
    let measure = (!p.measure.as_ref().is_some_and(Vec::is_empty)).then_some((MEASUREMENT_TRAITS, p.measure_type.as_deref()));
    let mut uses = steps.chain(measure).chain([(graph::STORAGE_TRAITS, None)]);
    if uses.any(|(k, t)| copied.iter().any(|n| n.traits == k && n.serves(t))) {
        return Ok(());
    }
    Err(format!("names zone \"{z}\", whose copies hold no instrument it uses (a step, its measurement or its storage), so no copy can be chosen for it"))
}

/// Some instrument of `kind` that an experiment of `zone` may use may serve a step naming `wanted`.
fn needed(graph: &Graph, (kind, zone): (NodeTraits, Option<&str>), wanted: Option<&str>) -> Result<(), String> {
    let class = class_label(kind);
    let all: Vec<&graph::Node> = graph.nodes_of_traits(kind).into_iter().filter(|n| n.ops.admits(zone)).collect();
    if all.is_empty() {
        return Err(format!("needs a {class} instrument, and this lab has none"));
    }
    // A blank type is refused by name later (`validate`).
    let blank = wanted.is_some_and(|w| w.trim().is_empty());
    if blank || all.iter().any(|n| n.serves(wanted)) {
        return Ok(());
    }
    let mut types: Vec<&str> = all.iter().filter_map(|n| n.instrument_type.as_deref()).collect();
    types.sort_unstable();
    types.dedup();
    Err(format!("needs a {class} \"{}\", and this lab's {class} instruments are {}", wanted.unwrap_or_default().trim(), types.join(", ")))
}

/// What a valid file holds, for the page's loaded-file sentence.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Described {
    pub experiments: usize,
    pub samples: (usize, usize),
    pub steps: (usize, usize),
    /// The last arrival, in minutes from the start of the run.
    pub last_arrival: f64,
}

/// What a file's events hold — after [`scenario`] has validated them exactly as a run would.
pub fn describe(events: &[DemandEvent]) -> Described {
    let span = |f: fn(&DemandEvent) -> usize| {
        let it = events.iter().map(f);
        (it.clone().min().unwrap_or(0), it.max().unwrap_or(0))
    };
    let last_arrival = events.iter().map(|e| e.time).fold(0.0, f64::max);
    Described { experiments: events.len(), samples: span(|e| e.samples), steps: span(|e| e.steps), last_arrival }
}
