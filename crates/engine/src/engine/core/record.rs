//! What happened, recorded as the output contract every report reads (rebuild slice 5a2,
//! ENGINE_PLAN 1.4): one `DotPath` per plate and one `ExperimentPath` per experiment, exactly as
//! the old walk built them, so `report::schedule::rows`, `occupancy.rs`, the metrics and the web
//! read the core's runs unchanged.
//!
//! Per plate: `steps[0]` is its storage node, and its retrieval stamps that node without
//! appending it; every later visit appends the instrument with `arrivals`/`idles`/`departures`
//! kept parallel. A visit's ARRIVAL is when the plate (or its group) joined that instrument's
//! queue, its IDLE is the wait from then to the start of service (plus any wait the device itself
//! reports), and its DEPARTURE the end of service. A job a failure moved from one queue to another
//! arrived when it FIRST queued for this visit (`Core::as_recorded`): the wait before the failure
//! and the hop it cost are waiting, not transit (rebuild slice 5b). A park appears as a visit to the plate's own
//! storage node between two steps; a disposal as a visit to the chute. A plate's SYNC WAIT is its
//! wait for its siblings before a converging step was routed (Q8), recorded before any arrival
//! stamp and never as transit.
//!
//! Failures are the walk's `Failure`s: a failure is recorded against the experiment whose
//! service failed, and closed (`latency`) by the next start of one of its rerouted entries. An
//! experiment whose waiting entries were moved by another's failure is marked rerouted too.

use super::entry::{Entry, ExpId, Map, NodeId, Visit};
use super::views::ExpView;
use crate::demand::DemandEvent;
use super::super::helpers::build_outcome;
use crate::engine::Outcome;
use crate::paths::{DotPath, ExperimentPath, Failure};
use crate::planning::Key;

/// A storage node a plate does not have yet (an owed plate of an oversized experiment).
pub(super) const NO_HOME: NodeId = NodeId::MAX;

/// One admitted experiment's record so far.
#[derive(Clone, Debug)]
struct Book {
    dots: Vec<DotPath>,
    failures: Vec<Failure>,
    rerouted: bool,
    admitted: f64,
    shape: (usize, usize),
}

/// Every admitted experiment's record, and the outcomes of those that finished, in finish order.
#[derive(Clone, Debug, Default)]
pub(super) struct Record {
    books: Map<ExpId, Book>,
    done: Vec<Outcome>,
    /// Every entry served so far: where, from when to when (a re-plan's fixed work, `snapshot`).
    served: Map<Key, (NodeId, f64, f64)>,
}

impl Record {
    /// `exp` was admitted at `now`: one dot per plate, none placed yet.
    pub fn open(&mut self, exp: &ExpView, now: f64) {
        let dots = (0..exp.plan.plates.len()).map(|p| DotPath::new(exp.id, p, NO_HOME)).collect();
        let measured = exp.plan.plates.iter().any(|p| p.measured);
        let steps = exp.plan.steps.len() - usize::from(measured);
        let shape = (exp.plan.plates.len().max(1), steps.max(1));
        self.books.insert(exp.id, Book { dots, failures: Vec::new(), rerouted: false, admitted: now, shape });
    }

    /// Plate `plate` keeps its slot at `node`.
    pub fn place(&mut self, exp: ExpId, plate: u16, node: NodeId) {
        self.dot(exp, plate).steps[0] = node;
    }

    /// `entry`, carrying `plates`, was served at `node` from `start` to `end`.
    pub fn served(&mut self, entry: &Entry, plates: &[u16], node: NodeId, span: (f64, f64)) {
        let (start, end) = span;
        self.served.insert(crate::scheduler::planned::key_of(entry), (node, start, end));
        for &p in plates {
            self.visit(entry.exp, p, node, (entry.ready, start - entry.ready, end));
            let dot = self.dot(entry.exp, p);
            *dot.parks.last_mut().expect("a visit was just recorded") = entry.visit == Visit::Park;
            dot.measured |= entry.visit == Visit::Measure;
        }
    }

    /// One visit to `node`: `(arrival, idle, departure)`. A retrieval stamps the storage node the
    /// dot already names.
    pub fn visit(&mut self, exp: ExpId, plate: u16, node: NodeId, stamps: (f64, f64, f64)) {
        let (arrival, idle, departure) = stamps;
        let dot = self.dot(exp, plate);
        if !(dot.arrivals.is_empty() && dot.steps == [node]) {
            dot.steps.push(node);
        }
        dot.arrivals.push(arrival);
        dot.departures.push(departure);
        dot.idles.push(idle);
        dot.parks.push(false);
        dot.idle_time += idle;
    }

    pub fn sync(&mut self, exp: ExpId, plate: u16, wait: f64) {
        self.dot(exp, plate).sync_wait += wait;
    }

    /// Plate `plate` waited `wait` minutes for a step's declared release (issue #24).
    pub fn planned(&mut self, exp: ExpId, plate: u16, wait: f64) {
        self.dot(exp, plate).planned_wait += wait;
    }

    pub fn trashed(&mut self, exp: ExpId, plate: u16) {
        self.dot(exp, plate).trashed = true;
    }

    pub fn failure(&mut self, exp: ExpId, failure: Failure) {
        let book = self.book(exp);
        book.failures.push(failure);
        book.rerouted = true;
    }

    /// The instruments a failure is recorded at at `t`, among the experiments still under way.
    pub fn failed_at(&self, t: f64) -> impl Iterator<Item = NodeId> + '_ {
        self.books.values().flat_map(|b| &b.failures).filter(move |f| f.time == t).map(|f| f.node)
    }

    /// One of `exp`'s entries was moved by a failure (its own or another experiment's).
    pub fn rerouted(&mut self, exp: ExpId) {
        self.book(exp).rerouted = true;
    }

    /// A rerouted entry of `exp` started at `start`: it answers every failure still open.
    pub fn answered(&mut self, exp: ExpId, start: f64) {
        for f in self.book(exp).failures.iter_mut().rev() {
            if f.latency.is_some() {
                return;
            }
            f.latency = Some(start - f.time);
        }
    }

    /// `exp` finished: its path, timed from its admission, becomes an outcome, with the copy it
    /// was placed in.
    pub fn close(&mut self, event: &DemandEvent, copy: Option<u16>) {
        let book = self.books.remove(&event.experiment_id).expect("an experiment closed that was never opened");
        let failures = (book.failures, book.rerouted);
        let path = ExperimentPath::assemble(event.experiment_id, event.priority, book.shape, book.dots, failures, book.admitted);
        self.done.push(build_outcome(event, book.admitted, path, copy));
    }

    /// Every entry served so far, by key: its instrument, start and end.
    pub fn served_so_far(&self) -> &Map<Key, (NodeId, f64, f64)> {
        &self.served
    }

    /// The finished experiments, in finish order.
    pub fn outcomes(self) -> Vec<Outcome> {
        self.done
    }

    /// How many admitted experiments have not finished.
    pub fn open_count(&self) -> usize {
        self.books.len()
    }

    /// When the admitted, unfinished `exp` was admitted.
    pub fn admitted(&self, exp: ExpId) -> f64 {
        self.books.get(&exp).unwrap_or_else(|| panic!("no record for experiment {exp}")).admitted
    }

    fn book(&mut self, exp: ExpId) -> &mut Book {
        self.books.get_mut(&exp).unwrap_or_else(|| panic!("no record for experiment {exp}"))
    }

    fn dot(&mut self, exp: ExpId, plate: u16) -> &mut DotPath {
        &mut self.book(exp).dots[plate as usize]
    }
}
