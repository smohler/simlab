//! The inverse of [`super::from_json`]: a week of `DemandEvent`s written as a submission, so
//! the page's "Save as a file" hands back a file that `--experiments` and the page's own
//! import both run.
//!
//! An event is written as exactly what its DAG declares: its processing steps (the slice
//! between the fixed retrieve stage and the measure + return stages, which `wrap` adds back),
//! each with its kind, its samples, its deps shifted down by one, its minutes and its
//! `max_wait` — a generated step's minutes were drawn at arrival and are written rather than
//! dropped. Every label and plate field the file format has is written too: `priority`,
//! `deadline`, `tickets`, `period`, `class`, `task`, `measure`, `trash`, `retrieve_min`,
//! `return_min` and `measure_min`. Read back, `wrap` rebuilds the same DAG step for step, the
//! labels are the ones the week carried, and the run on it is the run it came from
//! (`roundtrip.rs`), except that the file DECLARES what a generated run may have drawn for its
//! rule, so `Results.inputs` has nothing to report for it.
//!
//! Every experiment carries its plan since rebuild slice 4, and every figure of a generated
//! plan has a field: the steps with their drawn minutes, `measure` (the drawn subset), `trash`,
//! `retrieve_min`, `return_min` and `measure_min`. So a generated week on the random layout is
//! written exactly. (The drawn walk's experiments, which picked each step's class as a plate
//! reached it, had none to write, and a DAG used to be drawn here to stand in; it is gone.)
//! Some of a week still has no field in the file format, and [`caveats`] says which. There is one
//! (a rule that ranked on a `samples x steps` estimate was the other, and is gone with the
//! estimate: no rule ranks on rounds now, each reads the plan itself):
//!
//! - On a declared lab a generated plan's minutes are drawn from the class bins and scale a
//!   fresh draw of each serving instrument's own time (`Graph::served_on`); a file states
//!   minutes literally. [`week`] writes each at its class's mean on the lab, which is exact where
//!   a class's instruments share one constant time, and an average where they differ or where
//!   one declares a distribution (the file then runs that average every time).
//! - On a lab that states instrument types, a generated processing step takes a type only when
//!   the week runs (`paths::plan::typed`), so the file's steps name none. Its MEASUREMENT is named
//!   before it is written, as the run names it (`paths::plan::measured`), so the file states the
//!   measuring type and class.

use super::{Protocol, Step, Submission, class_label};
use crate::demand::DemandEvent;
use crate::parameters::Parameters;
use crate::graph::{Graph, MEASUREMENT_TRAITS, NodeTraits, STORAGE_TRAITS};
use crate::paths::dag::{DagStep, ExperimentDag};
use crate::paths::plan::{in_served_units, measured};
use lab_manifest::Timing;

/// The facility the week was drawn for, and its parameters: what a drawn figure is restated
/// against when it is written (`in_served_units`).
pub type Facility<'a> = (&'a Graph, &'a Parameters);

/// The whole week as a submission, in event order; refused by name when an experiment carries
/// a label the file format cannot hold as it is, rather than writing a file its own loader
/// refuses or silently changing the label.
///
/// A generated plan's figures were drawn from the class bins and scale each serving instrument's
/// own draw (`Graph::served_on`); a file's are literal on any instrument. So each drawn figure is
/// written as its class's mean on `at`'s facility makes it: unchanged on the random layout, and on
/// a declared lab exactly what every instrument of a class runs when they share one constant time
/// ([`caveats`] says when they do not).
///
/// Each generated measurement is first named as a run of `seed` on `at` names it
/// (`paths::plan::measured`, #130), so on a lab that names its measuring types the file states the
/// type and class each experiment is measured at, in that type's units.
///
/// Derived work (`spawn.rs`) is written back where it came from, as its parent step's `spawns`.
pub fn week(events: &[DemandEvent], at: Facility, seed: u64) -> Result<Submission, String> {
    let events = &measured::name_week(events, at.0, at.1, seed);
    let mut experiments = Vec::new();
    for (i, e) in events.iter().enumerate().filter(|(_, e)| !super::spawn::is_child(e)) {
        let mut p = protocol(e, at).map_err(|m| format!("experiment {i}: {m}"))?;
        for (step, child) in super::spawn::of(events, e.experiment_id) {
            p.steps[step as usize].spawns = Some(Box::new(protocol(child, at).map_err(|m| format!("experiment {i}, step {step} spawns: {m}"))?));
        }
        experiments.push(p);
    }
    Ok(Submission { experiments })
}

/// A share as the file holds it: 1 to `u32::MAX` tickets (`validate::labels` refuses 0).
fn tickets(t: Option<usize>) -> Result<Option<u32>, String> {
    match t {
        Some(0) => Err("carries 0 tickets, which an experiment file refuses; set ticket_min to at least 1".into()),
        Some(t) => u32::try_from(t).map(Some).map_err(|_| format!("carries {t} tickets, more than a file holds ({})", u32::MAX)),
        None => Ok(None),
    }
}

fn protocol(e: &DemandEvent, at: Facility) -> Result<Protocol, String> {
    let dag = e.dag.as_deref().ok_or("carries no plan")?;
    let derived = dag.spawned.map(|s| s.due_in);
    let units = |m: f64, (class, wanted): (NodeTraits, Option<&str>)| if dag.drawn { in_served_units(m, class, wanted, at.0, at.1) } else { m };
    let steps = processing(dag).iter().map(|s| step(s, units(s.duration, (s.kind, s.instrument_type.as_deref())))).collect();
    let storage = |v: &Option<Vec<f64>>| v.as_ref().map(|v| v.iter().map(|&m| units(m, (STORAGE_TRAITS, None))).collect());
    Ok(Protocol {
        name: None, count: None, due_in: derived.flatten(), samples: dag.samples as usize, steps, submit_time: if derived.is_some() { 0.0 } else { e.time }, priority: e.priority, deadline: e.deadline,
        tickets: tickets(e.tickets)?, class: e.class, task: e.task.clone(), period: e.period, measure: dag.measure.clone(),
        trash: (!dag.trash.is_empty()).then(|| dag.trash.clone()), retrieve_min: storage(&dag.retrieve),
        measure_type: dag.measurement_type().map(str::to_string), return_min: storage(&dag.returns), measure_min: dag.measurement_minutes().map(|m| units(m, (dag.measurement_class(), dag.measurement_type()))),
        measure_kind: (dag.measurement_class() != MEASUREMENT_TRAITS).then(|| class_label(dag.measurement_class()).to_string()),
        repeat: None, zone: dag.zone.clone(),
    })
}

/// Everything between the retrieve stage (index 0) and measure + return (the last two): the
/// layout `dag::draw` and `dag::wrap` both emit.
pub fn processing(dag: &ExperimentDag) -> &[DagStep] {
    let n = dag.steps.len();
    if n < 3 { &[] } else { &dag.steps[1..n - 2] }
}

/// Deps on the retrieve stage are left out: `wrap` attaches a step with none to it. `duration`
/// is the step's minutes as the file states them ([`week`]), or the distribution it declared,
/// written back as the table it was read from rather than as its mean.
fn step(s: &DagStep, minutes: f64) -> Step {
    let deps = s.deps.iter().filter(|&&d| d > 0).map(|&d| d - 1).collect();
    let duration = s.spread.clone().map_or(Timing::Fixed(minutes), Timing::Distribution);
    let w = &s.window;
    let (name, release_at, expires, due) = (w.name.clone(), w.release_at, w.expires, w.due);
    Step { name, instrument_type: s.instrument_type.clone(), kind: class_label(s.kind).to_string(), samples: s.samples.clone(), deps, duration, max_wait: s.max_wait, release_at, expires, due, spawns: None }
}

/// Why a file written from `events` for `at`'s facility may not reproduce their run under its
/// rule, one sentence each; empty when everything the week carries has a field in the file.
pub fn caveats(events: &[DemandEvent], at: Facility) -> Vec<&'static str> {
    let (graph, params) = at;
    let any = |f: fn(&DemandEvent) -> bool| events.iter().any(f);
    let mut out = Vec::new();
    if any(|e| e.dag.as_deref().is_some_and(|d| d.drawn)) && uneven(graph, params) {
        out.push("Some instruments of one class on this lab run at different times, or draw their time from a distribution. A generated time is drawn on the instrument that runs it, and a file states one fixed time per step, so the file times each class at its average.");
    }
    if any(|e| e.dag.as_deref().is_some_and(|d| d.drawn)) && crate::paths::plan::typed::has_types(graph) {
        out.push("This lab states instrument types. A generated step takes a type when the week runs, drawn from the run's seed, and the file is written before that, so its steps name no type and run anywhere in their class.");
    }
    out
}

/// Some class holds instruments whose own mean times differ, or an instrument draws its time from
/// a distribution, so one fixed figure per step cannot be what each of them runs
/// (`Graph::served_on`).
fn uneven(graph: &Graph, params: &Parameters) -> bool {
    let mean = |n: &crate::graph::Node| n.processing.as_ref().map_or_else(|| n.traits.processing_time(params), |d| d.mean());
    let drawn = |n: &crate::graph::Node| n.processing.as_ref().is_some_and(|d| !d.is_constant());
    graph.nodes.iter().any(|a| drawn(a) || graph.nodes.iter().any(|b| a.traits == b.traits && mean(a) != mean(b)))
}

/// The file's text: one experiment per line, so a week of 900 reads (and diffs) as 900 lines
/// rather than tens of thousands, and still parses as the one JSON document it is.
pub fn to_text(sub: &Submission) -> String {
    let lines: Vec<String> =
        sub.experiments.iter().map(|p| serde_json::to_string(p).expect("a protocol serializes")).collect();
    format!("{{\"experiments\": [\n{}\n]}}\n", lines.join(",\n"))
}
