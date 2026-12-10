//! `spawns` (issue #27): DERIVED work. A step may declare an experiment of its own that its
//! completion releases, such as the spent media a feed collects, which goes on to an analyzer
//! while the plate it came from goes home. The derived experiment has its own plates, its own
//! storage slot and its own name in the results; its `due_in` counts from the instant it is
//! released. Its `submit_time` is ignored, it may not carry a `deadline` (there is no fixed
//! minute to give), a `count`, or a `spawns` of its own, and a counted entry may not spawn
//! (each copy would need its own).
//!
//! Each derived experiment is an event like any other, marked with where it comes from
//! (`paths::dag::Spawned`); the engine releases it when every plate of its parent step is
//! performed, and cancels it, counted, when one of them never is (expired or given up on).

use super::{Protocol, Step};
use crate::demand::DemandEvent;
use crate::parameters::Parameters;
use crate::paths::Spawned;
use std::collections::HashMap;
use std::sync::Arc;

/// The derived experiments `steps` declare, taken out of them: each an event marked with
/// `parent` (the parent's id before `finalize`) and its step, timed at `submit` until released.
pub(super) fn children(parent: usize, submit: f64, steps: &mut [Step], params: &Parameters) -> Result<Vec<DemandEvent>, String> {
    let mut out = Vec::new();
    for (k, s) in steps.iter_mut().enumerate() {
        let Some(child) = s.spawns.take() else { continue };
        let due_in = refused(&child).map_err(|why| format!("step {k} spawns: {why}"))?;
        let (mut event, _) = super::event(CHILD, Protocol { due_in: None, ..*child }, params).map_err(|why| format!("step {k} spawns: {why}"))?;
        event.time = submit;
        let dag = Arc::get_mut(event.dag.as_mut().expect("every event carries a plan")).expect("not shared yet");
        dag.spawned = Some(Spawned { parent, step: k as u16, due_in });
        out.push(event);
    }
    Ok(out)
}

/// The id a derived event carries until `finalize`: never a file index, so never a parent's.
const CHILD: usize = usize::MAX;

/// What a derived experiment may not say; its `due_in` when it may.
fn refused(child: &Protocol) -> Result<Option<f64>, String> {
    if child.deadline.is_some() || child.count.is_some() {
        return Err("a derived experiment takes due_in, not deadline or count".into());
    }
    if child.steps.iter().any(|s| s.spawns.is_some()) {
        return Err("a derived experiment may not spawn one of its own".into());
    }
    Ok(child.due_in)
}

/// `demand::finalize` (arrival order, ids from 0), with each derived event's parent renumbered
/// from its file index to its new id.
pub(super) fn finalize(events: &mut Vec<DemandEvent>) {
    let mut order: Vec<usize> = (0..events.len()).collect();
    order.sort_by(|&a, &b| events[a].time.total_cmp(&events[b].time));
    let new_id: HashMap<usize, usize> = order.iter().enumerate().filter(|&(_, &pos)| !is_child(&events[pos])).map(|(rank, &pos)| (events[pos].experiment_id, rank)).collect();
    // Moved, not cloned, so each derived event's plan is its own to renumber (`Arc::get_mut`).
    let mut slots: Vec<Option<DemandEvent>> = std::mem::take(events).into_iter().map(Some).collect();
    let mut sorted: Vec<DemandEvent> = order.iter().map(|&pos| slots[pos].take().expect("each once")).collect();
    for (rank, e) in sorted.iter_mut().enumerate() {
        e.experiment_id = rank;
        if is_child(e) {
            let dag = Arc::get_mut(e.dag.as_mut().expect("checked")).expect("a derived event's plan is its own");
            let s = dag.spawned.as_mut().expect("checked");
            s.parent = new_id[&s.parent];
        }
    }
    *events = sorted;
}

/// The derived events of experiment `parent`, each with its parent step.
pub(super) fn of(events: &[DemandEvent], parent: usize) -> impl Iterator<Item = (u16, &DemandEvent)> {
    let from = move |e: &DemandEvent| e.dag.as_ref().and_then(|d| d.spawned).filter(|s| s.parent == parent).map(|s| s.step);
    events.iter().filter_map(move |e| from(e).map(|step| (step, e)))
}

pub(super) fn is_child(e: &DemandEvent) -> bool {
    e.dag.as_ref().is_some_and(|d| d.spawned.is_some())
}
