//! The kinds of instrument a week asks for, and a lab made of so many of each.

use super::Week;
use crate::demand::{self, DemandEvent};
use crate::graph::{every_class, lab::traits_of, Graph, same_type, Node, NodeCapacity, NodeDuration, NodeTraits, MIX_CLASSES, STORAGE_TRAITS, TRASH_TRAITS};
use crate::paths::plan::measured;
use crate::{protocol, scheduler};
use lab_manifest::{Bench, Capacity, Duration, Instrument, Lab, Manifest, Transit};

/// One kind of instrument: a class, and the type the experiments name within it, if they name any.
#[derive(Debug, Clone, PartialEq)]
pub struct Kind {
    pub class: NodeTraits,
    pub instrument_type: Option<String>,
}

impl Kind {
    /// What an instrument of it is called: its type, what its class is for, or its class.
    pub fn name(&self) -> &str {
        match &self.instrument_type {
            Some(t) => t,
            None => protocol::class_label(self.class),
        }
    }

    pub(super) fn holds(&self, n: &Node) -> bool {
        self.class == n.traits && self.is(n.instrument_type.as_deref())
    }

    fn is(&self, other: Option<&str>) -> bool {
        match (self.instrument_type.as_deref(), other) {
            (Some(a), Some(b)) => same_type(a, b),
            (a, b) => a.is_none() && b.is_none(),
        }
    }

    /// Instrument `n` of it, timed and operated as the first of its kind in `like` is (its time,
    /// hours, failures, setup, batch and attended minutes), else as its class is by the parameters.
    fn instrument(&self, n: usize, like: Option<&Manifest>) -> Instrument {
        let same = |i: &Instrument| traits_of(i) == self.class && self.is(i.instrument_type.as_deref());
        let model = like.and_then(|m| m.instruments().map(|(_, i)| i).find(|i| same(i)));
        let (capacity, duration) = stated(self.class);
        let base = model.cloned().unwrap_or_else(Instrument::plain);
        Instrument { name: format!("{} {n}", self.name()), capacity, duration, instrument_type: self.instrument_type.clone(), ..base }
    }
}

/// A class as a manifest states it.
fn stated(class: NodeTraits) -> (Capacity, Option<Duration>) {
    let duration = match class.duration {
        NodeDuration::ShortDuration => Duration::Short,
        NodeDuration::LongDuration => Duration::Long,
    };
    match class.capacity {
        NodeCapacity::SingleSample => (Capacity::Single, Some(duration)),
        NodeCapacity::MultiSample => (Capacity::Multi, Some(duration)),
        NodeCapacity::Trash => (Capacity::Trash, None),
        NodeCapacity::Storage => (Capacity::Storage, None),
    }
}

/// Every kind the week's steps ask for, with storage and trash, which every lab has; by class, then
/// in the order first asked. A step that names no type runs on any instrument of its class, so a
/// class asked for by type needs no untyped instrument. A measurement nothing is measured at
/// (`"measure": []`) asks for nothing, so a file that measures nothing starts with no Single/Long.
pub(super) fn kinds(week: &Week) -> Result<Vec<Kind>, String> {
    let mut found: Vec<Kind> = Vec::new();
    for e in &events(week)? {
        for s in e.dag.iter().flat_map(|d| d.visited()) {
            let kind = Kind { class: s.kind, instrument_type: s.instrument_type.as_deref().map(|t| t.trim().to_string()) };
            if !found.iter().any(|k| k.class == kind.class && k.is(kind.instrument_type.as_deref())) {
                found.push(kind);
            }
        }
    }
    let whole = [STORAGE_TRAITS, TRASH_TRAITS].into_iter().chain(weighted(week));
    found.extend(whole.map(|class| Kind { class, instrument_type: None }));
    Ok(every_class().into_iter().flat_map(|c| of_class(&found, c)).collect())
}

fn of_class(found: &[Kind], class: NodeTraits) -> Vec<Kind> {
    let typed: Vec<Kind> = found.iter().filter(|k| k.class == class && k.instrument_type.is_some()).cloned().collect();
    if !typed.is_empty() { typed } else { found.iter().find(|k| k.class == class).cloned().into_iter().collect() }
}

/// The classes a generated week may draw (`class_mix`), whether or not this one drew a step of each:
/// a lab without one is refused (`labweek::check_classes`). Its measurement is a kind its steps ask
/// for: [`events`] names it as the run on the lab on hand does.
fn weighted(week: &Week) -> Vec<NodeTraits> {
    if week.experiments.is_some() {
        return Vec::new();
    }
    MIX_CLASSES.iter().zip(week.params.class_mix).filter(|(_, w)| *w > 0.0).map(|(c, _)| *c).collect()
}

/// The week's experiments, each generated measurement named as a run on the lab on hand names it
/// (`paths::plan::measured`, #130): on a lab that names its measuring types the week asks for them,
/// not for an untyped Single/Long.
fn events(week: &Week) -> Result<Vec<DemandEvent>, String> {
    if let Some(text) = week.experiments {
        return protocol::from_submission(protocol::parse(text)?, week.params, week.seed);
    }
    scheduler::inputs::check_week(&week.params.scheduler_type, week.params)?;
    let events = demand::generate(week.params, week.seed);
    let Some(m) = week.lab.filter(|m| m.lab.measure.is_some()) else { return Ok(events) };
    let mut params = week.params.clone();
    crate::graph::lab::apply(&mut params, m);
    let graph = Graph::from_lab(m, &params)?;
    Ok(measured::name_week(&events, &graph, &params, week.seed))
}

/// A lab of `counts[k]` instruments of each kind: benches as big as the parameters', each kind dealt
/// across them, and the transit of the lab on hand. Its benches are new, so the lab's carriers,
/// which name benches, are not carried over: a sized lab's moves take their transit. Its name and
/// the types it measures on are the lab on hand's, each measuring type it holds (#130).
pub(super) fn lab_of(kinds: &[Kind], counts: &[usize], week: &Week) -> Manifest {
    let per_bench = week.params.ipb_num.max(1);
    let all: Vec<Instrument> = kinds.iter().zip(counts).flat_map(|(k, &n)| (1..=n).map(|i| k.instrument(i, week.lab))).collect();
    let mut benches: Vec<Bench> = (1..=all.len().div_ceil(per_bench)).map(|b| Bench { name: format!("Bench {b}"), instruments: Vec::new(), zone: None }).collect();
    let n = benches.len();
    for (j, i) in all.into_iter().enumerate() {
        benches[j % n].instruments.push(i);
    }
    let transit = week.lab.map_or_else(Transit::default, |m| m.transit.clone());
    let operators = week.lab.and_then(|m| m.operators.clone());
    let lab = Lab { name: week.lab.and_then(|m| m.lab.name.clone()), measure: measure(week.lab, kinds) };
    Manifest { lab, transit, benches, operators, zones: Vec::new(), carriers: Vec::new() }
}

/// The lab on hand's measuring types that `kinds` holds as a single or multi instrument, or none.
fn measure(lab: Option<&Manifest>, kinds: &[Kind]) -> Option<Vec<String>> {
    let works = |k: &&Kind| matches!(k.class.capacity, NodeCapacity::SingleSample | NodeCapacity::MultiSample);
    let held = |t: &&String| kinds.iter().filter(works).any(|k| k.is(Some(t.as_str())));
    let kept: Vec<String> = lab?.lab.measure.as_ref()?.iter().filter(held).cloned().collect();
    (!kept.is_empty()).then_some(kept)
}
