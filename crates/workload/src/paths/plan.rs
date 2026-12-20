//! An experiment's PLAN: everything it declares it needs, before anything is dispatched.
//!
//! Nothing here touches `Devices`, and nothing here draws (the generator, [`draw`], draws a
//! DAG; this file reads one). `plan/tests.rs` has no `Devices` in scope at all.
//!
//! Rebuild slice 4 deleted the S-93 `Route`/`Stage`/`Phase` planner that lived here. It planned
//! the DRAWN walk, whose processing stages had no class until a plate reached them
//! (`traits: None`), and it was read only by that walk's phase list; every experiment now
//! carries a DAG whose every stage names its class, so the [`Plan`] below is the one plan.

use std::sync::Arc;

use crate::graph::{Graph, NodeTraits, STORAGE_TRAITS};
use crate::paths::dag::{DagStep, ExperimentDag};
use crate::parameters::Parameters;

// The experiment's full declared need (rebuild slice 3, ENGINE_PLAN section 3.1): what the
// rebuilt engine reads and `paths::work` measures. Built from the DAG every event carries.

/// An experiment's whole declared need: its steps in topological order (every `deps` entry a
/// lower index) and one [`PlatePlan`] per plate. Retrieve and return are per plate, not steps.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub steps: Vec<PlanStep>,
    pub plates: Vec<PlatePlan>,
}

/// One step: an instrument class, the plates that meet there, the steps that finish first,
/// its planned minutes, whether those minutes were DECLARED (honoured on any instrument) or
/// are the class's mean (rescaled per instrument, [`Plan::minutes_on`]), whether they are the
/// instrument's OWN time because a file left them out (`own_time`: drawn at the visit,
/// [`Plan::served_on`]; the planned figure is then the class mean), and `max_wait`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanStep {
    pub class: NodeTraits,
    pub plates: Vec<u16>,
    pub deps: Vec<u16>,
    pub minutes: f64,
    pub declared: bool,
    pub own_time: bool,
    pub max_wait: Option<f64>,
    /// A file's step that states its minutes as a distribution: `minutes` is its mean, declared,
    /// and each visit draws from it ([`Plan::step_draw`]).
    pub spread: Option<lab_manifest::Distribution>,
    /// The instrument type it requires within its class, if it names one (`Node::serves`).
    pub instrument_type: Option<Arc<str>>,
    /// Its name, release, expiry and due time, as declared (`paths::window`).
    pub window: super::Window,
}

/// One plate's ends: the minutes its retrieval and its return hold storage, whether it is
/// measured, and the step after which it is discarded (`None`: it returns to storage).
#[derive(Debug, Clone, PartialEq)]
pub struct PlatePlan {
    pub retrieve_min: f64,
    pub return_min: f64,
    pub measured: bool,
    pub trash_after: Option<u16>,
    /// A file left the retrieval's (the return's) minutes out: the storage instrument's own time,
    /// drawn at the visit (staging still added to a retrieval); the figure above is its mean.
    pub own_retrieve: bool,
    pub own_return: bool,
}

impl Plan {
    /// The plan a DAG declares (`dag::wrap`/`plan::draw` layout): its processing steps, then a
    /// measurement of the measured plates after its leaves (Single/Long, or the class of the
    /// measuring instrument a lab's `measure` drew, `measured.rs`), and each plate's ends.
    /// A file's step of 0 minutes ("the instrument's own") plans the class's mean on `graph`
    /// and is not declared; a DRAWN figure is not declared either, and is carried in the mean
    /// units of what may serve it (its type's instruments if it names one, else its class's:
    /// `in_served_units`), so [`Plan::minutes_on`] gives what the walk takes.
    pub fn from_dag(dag: &ExperimentDag, graph: &Graph, params: &Parameters) -> Plan {
        let measured = dag.measured();
        let mut steps: Vec<PlanStep> = processing_slice(dag).iter().map(|s| planned(dag, s, graph, params)).collect();
        if !measured.is_empty() {
            let deps = (0..steps.len() as u16).filter(|i| !steps.iter().any(|s| s.deps.contains(i))).collect();
            let (class, wanted) = (dag.measurement_class(), dag.measurement_type());
            let minutes = figure(dag, dag.measurement_minutes(), (class, wanted), graph, params);
            let own_time = dag.measurement_minutes().is_none() && !dag.drawn;
            steps.push(PlanStep { class, plates: measured.clone(), deps, minutes, declared: false, own_time, max_wait: None, spread: None, instrument_type: wanted.map(Arc::from), window: super::Window::default() });
        }
        let plates = (0..dag.samples).map(|p| plate(dag, p, &measured, graph, params)).collect();
        Plan { steps, plates }
    }

    /// The first later step that depends on `step`, if any: the one a rule looks ahead to. The
    /// last processing step leads to the measurement step.
    pub fn first_successor(&self, step: usize) -> Option<usize> {
        (step + 1..self.steps.len()).find(|&j| self.steps[j].deps.contains(&(step as u16)))
    }

    /// Step `step`'s minutes on `node`: the declared minutes on any instrument, else the class
    /// mean rescaled by this instrument's own mean (`Graph::transfer_duration`'s rule), which
    /// is the identity on a statistical node.
    pub fn minutes_on(&self, step: usize, node: usize, graph: &Graph, params: &Parameters) -> f64 {
        let s = &self.steps[step];
        if s.declared || graph.nodes[node].processing.is_none() {
            return s.minutes;
        }
        let class = served_mean(graph, s.class, s.instrument_type.as_deref(), params);
        if class <= 0.0 { s.minutes } else { s.minutes * node_mean(graph, node, params) / class }
    }

    /// Step `step`'s minutes when `node` SERVES it (rebuild slice 5b): [`Plan::minutes_on`],
    /// except on an instrument whose own time is a distribution, which DRAWS it at the visit and
    /// scales the draw by the plan's figure over the class mean (`Graph::served_on`'s rule), so
    /// a declared `uniform(5, 60)` handler runs uniform times, not its mean; and a step a file
    /// left unstated, which takes one draw of the instrument's own time (`Graph::sample_duration`:
    /// its own distribution on a lab, its class bin on the random layout). The mean of either is
    /// [`Plan::minutes_on`], which is what a rule reads. A declared step's minutes are literal.
    pub fn served_on(&self, step: usize, node: usize, graph: &Graph, params: &Parameters, rng: &mut impl rand::Rng) -> f64 {
        let s = &self.steps[step];
        if s.own_time {
            return graph.sample_duration(node, params, rng);
        }
        let drawn = graph.nodes[node].processing.as_ref().filter(|d| !d.is_constant());
        let (Some(own), false) = (drawn, s.declared) else { return self.minutes_on(step, node, graph, params) };
        let class = served_mean(graph, s.class, s.instrument_type.as_deref(), params);
        let draw = own.sample(rng);
        if class > 0.0 { draw * s.minutes / class } else { draw }
    }

    /// Step `step`'s own draw when a file states its minutes as a distribution: what the visit
    /// runs on ANY instrument, the serving instrument's own time neither replacing nor scaling it
    /// (the step's spread is the protocol's, the instrument's is how it serves a step that states
    /// none). Its mean is the declared figure a rule reads ([`Plan::minutes_on`]). `None` for
    /// every other step. The caller hands it a stream of its own (`dispatch.rs`).
    pub fn step_draw(&self, step: usize, rng: &mut impl rand::Rng) -> Option<f64> {
        let d = self.steps[step].spread.clone()?;
        Some(crate::graph::lab::distribution(&lab_manifest::Timing::Distribution(d)).sample(rng))
    }
}

/// Plate `p`'s ends: staging plus its retrieval, its return, whether it is measured, and the
/// last processing step naming it when it is discarded there.
fn plate(dag: &ExperimentDag, p: u16, measured: &[u16], graph: &Graph, params: &Parameters) -> PlatePlan {
    let at = |v: &Option<Vec<f64>>| v.as_ref().map(|v| v[p as usize]);
    let trash_after = dag.trash.contains(&p).then(|| last_step(dag, p)).flatten();
    PlatePlan {
        retrieve_min: super::STAGING_TIME + figure(dag, at(&dag.retrieve), (STORAGE_TRAITS, None), graph, params),
        return_min: figure(dag, at(&dag.returns), (STORAGE_TRAITS, None), graph, params),
        measured: measured.contains(&p),
        trash_after,
        own_retrieve: at(&dag.retrieve).is_none() && !dag.drawn,
        own_return: at(&dag.returns).is_none() && !dag.drawn,
    }
}

fn last_step(dag: &ExperimentDag, p: u16) -> Option<u16> {
    processing_slice(dag).iter().rposition(|s| s.samples.contains(&p)).map(|i| i as u16)
}

/// A DAG step as a plan step: deps on the retrieve stage (index 0) dropped, the rest shifted.
fn planned(dag: &ExperimentDag, s: &DagStep, graph: &Graph, params: &Parameters) -> PlanStep {
    let deps = s.deps.iter().filter(|&&d| d > 0).map(|&d| (d - 1) as u16).collect();
    let minutes = ExperimentDag::step_minutes(s);
    let (declared, own_time) = (minutes.is_some() && !dag.drawn, minutes.is_none() && !dag.drawn);
    let needs = (s.kind, s.instrument_type.as_deref());
    PlanStep {
        class: s.kind, plates: s.samples.clone(), deps, minutes: figure(dag, minutes, needs, graph, params), declared, own_time,
        max_wait: s.max_wait, spread: s.spread.clone(), instrument_type: s.instrument_type.as_deref().map(Arc::from), window: s.window.clone(),
    }
}

/// A stage's planned minutes for what it needs (a class, and a type of it if it names one): a
/// file's figure as stated, a drawn figure in the mean units of the instruments that may serve it
/// (`in_served_units`), nothing at all that mean itself.
fn figure(dag: &ExperimentDag, minutes: Option<f64>, (class, wanted): (NodeTraits, Option<&str>), graph: &Graph, params: &Parameters) -> f64 {
    match minutes {
        Some(m) if dag.drawn => in_served_units(m, class, wanted, graph, params),
        Some(m) => m,
        None => served_mean(graph, class, wanted, params),
    }
}

/// A figure drawn from `class`'s bin, restated against the class's mean on `graph`: unchanged
/// on a statistical graph (no instrument has its own time), scaled by class mean / bin mean on
/// a declared lab, which is what `Graph::planned_on` then undoes per instrument.
pub fn in_class_units(m: f64, class: NodeTraits, graph: &Graph, params: &Parameters) -> f64 {
    in_served_units(m, class, None, graph, params)
}

/// [`in_class_units`] against the mean of the instruments that may serve a step naming `wanted`
/// (#60): a drawn step that names a type is planned in that type's units, so on an instrument of
/// its type it plans the figure scaled by that instrument's own time, not by the class's mean.
fn in_served_units(m: f64, class: NodeTraits, wanted: Option<&str>, graph: &Graph, params: &Parameters) -> f64 {
    let own = graph.nodes_of_traits(class).iter().any(|n| n.processing.is_some());
    let bin = class.processing_time(params);
    if own && bin > 0.0 { m * served_mean(graph, class, wanted, params) / bin } else { m }
}

/// Everything between the fixed retrieve stage (index 0) and the fixed measure + return stages.
fn processing_slice(dag: &ExperimentDag) -> &[DagStep] {
    let n = dag.steps.len();
    if n < 3 { &[] } else { &dag.steps[1..n - 2] }
}

/// One instrument's mean minutes: its own timing on a declared lab, else its class's bin.
fn node_mean(graph: &Graph, node: usize, params: &Parameters) -> f64 {
    let n = &graph.nodes[node];
    n.processing.as_ref().map_or_else(|| n.traits.processing_time(params), |d| d.mean())
}

/// The mean over the class's instruments on `graph`; the bin mean when it has none.
pub fn class_mean(graph: &Graph, class: NodeTraits, params: &Parameters) -> f64 {
    served_mean(graph, class, None, params)
}

/// [`class_mean`] over the instruments of the class that may serve a step naming `wanted`.
fn served_mean(graph: &Graph, class: NodeTraits, wanted: Option<&str>, params: &Parameters) -> f64 {
    let (sum, n) = graph.nodes.iter().filter(|n| n.traits == class && n.serves(wanted)).fold((0.0, 0usize), |(s, k), n| (s + node_mean(graph, n.id, params), k + 1));
    if n == 0 { class.processing_time(params) } else { sum / n as f64 }
}

pub mod draw;
pub mod measured;
pub mod typed;

#[cfg(test)]
mod tests;
