//! The event core's unit tests (rebuild slice 5a). Each builds its state with the core's own
//! types and the methods the engine will call; nothing here drives `engine::run`.
//!
//! - `events`: the same-instant order and the forward-only clock.
//! - `pick`: FIFO by join order and the FIFO tie-break of every keyed pick (Q2).
//! - `route`: the shared routers on candidates built by `Server::candidate`.
//! - `admit`: admission picks through the gate, FIFO by submission as every tie-break.
//! - `gate`: storage never over capacity; head-of-line blocking; the oversized exception.
//! - `progress`: readiness from deps and Q8's converging group.
//! - `views`: what a rule reads.
//!
//! The tests that run the loop WHOLE on declared labs (`lab`, `fleet`, `fcfsrun`, `hold`,
//! `failure`, `repair`, `order`) read the timetable through `report::schedule::rows`, a layer
//! above the engine, so they moved to `tests/it/metrics/corelab/` (crates phase 1,
//! behaviour-preserving).

mod admit;
mod events;
mod gate;
mod gateprop;
mod pick;
mod progress;
mod route;
mod views;

use super::{EntryIds, ExpView, Experiments, Job, Layout, Visit};
use crate::demand::DemandEvent;
use crate::graph::{MEASUREMENT_TRAITS, NodeCapacity, NodeDuration, NodeTraits, STORAGE_TRAITS};
use crate::paths::plan::{Plan, PlanStep, PlatePlan};
use std::sync::Arc;

pub const SINGLE: NodeTraits = STORAGE_TRAITS;
pub const LONG: NodeTraits = MEASUREMENT_TRAITS;
pub const MULTI: NodeTraits = NodeTraits { capacity: NodeCapacity::MultiSample, duration: NodeDuration::ShortDuration };

/// A plan step of `class` over `plates`, after `deps`, of `minutes`.
pub fn step(class: NodeTraits, plates: &[u16], deps: &[u16], minutes: f64) -> PlanStep {
    PlanStep { class, plates: plates.to_vec(), deps: deps.to_vec(), minutes, declared: true, own_time: false, max_wait: None, spread: None, instrument_type: None, window: Default::default() }
}

/// A plan of `steps` over `plates` plates, each with 1-minute ends; `trashed` are disposed of
/// after their last step.
pub fn plan(steps: Vec<PlanStep>, plates: u16, trashed: &[u16]) -> Arc<Plan> {
    let last = |p: u16| steps.iter().rposition(|s| s.plates.contains(&p)).map(|i| i as u16);
    let plate = |p: u16| PlatePlan { retrieve_min: 1.0, return_min: 1.0, measured: false, trash_after: trashed.contains(&p).then(|| last(p)).flatten(), own_retrieve: false, own_return: false };
    let plates = (0..plates).map(plate).collect();
    Arc::new(Plan { steps, plates })
}

/// A one-plate job of experiment `exp`, processing step 0.
pub fn job(exp: usize) -> Job {
    Job { exp, step: 0, visit: Visit::Process, plate: Some(0), plates: 1, time_sensitive: false, attempts: 0, from: 0 }
}

/// Experiments `0..`, submitted at `submits[i]`, each one plate through one Single step of
/// `minutes[i]` (so their `work_total` differs by their minutes).
pub fn experiments(submits: &[f64], minutes: &[f64], layout: &Layout) -> Experiments {
    let view = |(i, (&t, &m)): (usize, (&f64, &f64))| {
        let e = DemandEvent { time: t, experiment_id: i, samples: 1, steps: 1, ..DemandEvent::default() };
        ExpView::new(&e, plan(vec![step(SINGLE, &[0], &[], m)], 1, &[]), None, layout)
    };
    Experiments::new(submits.iter().zip(minutes).enumerate().map(view).collect())
}

/// `n` entries of experiments `exps`, all joining at `ready`, in that order.
pub fn entries(ids: &mut EntryIds, exps: &[usize], ready: f64) -> Vec<super::Entry> {
    exps.iter().map(|&x| job(x).enter(ids.issue(), ready, 10.0)).collect()
}
