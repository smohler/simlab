//! What a cloud run is doing WHILE it runs (S-164).
//!
//! A cloud run is one long call. `POST /api/simulate` answers only when the whole run is over,
//! so the 2D lab was blank for its entire duration and every dot moved afterwards; the CLI
//! measured no better — one line, then 37 seconds of silence, then the report in a burst. Both
//! front ends had nothing to show because nothing published progress. So this is a sink BELOW
//! the presentation layer: `Cloud` writes what the fleet told it, the terminal gets a line for
//! free, and the web polls `GET /api/progress` for the rest.
//!
//! ONLY device-reported facts are COUNTED here. `submitted` is a task the queue accepted, a
//! [`Done`] is a device's own stamps, `refused` is a device saying it failed. Never the host's
//! predicted schedule — which on patience expiry is most of a run (`fidelity::report`), and
//! which would animate smoothly while every device 500ed.
//!
//! [`Phase`] is the one host-side fact, and it is not an exception to that rule: it says what
//! the HOST is doing, never what a device did, so it can report a bring-up without inventing a
//! visit. It exists because the counts alone cannot distinguish a fleet still coming up from a
//! run that never started — both are zero (S-169).
//!
//! [`Run`] is the whole of the behaviour and owns no global; `sink.rs`'s five free functions are
//! that type reached through one process-wide slot. Tests take the type, not the slot — a global
//! armed by every `Cloud` in the suite cannot be asserted against from a threaded test runner.
//!
//! In a SUBFOLDER for [`super::wait`]'s reason: `transport/` is at its 16-file ceiling. Items
//! are `pub` because the route reads [`snapshot`] from a build where `cloud` may be off, and
//! gating the module instead would cfg six private helpers to say one thing.

mod sink;

pub use sink::{arm, deploying, settled, snapshot, submitted};

use super::{Completion, Operation, Settled};
use crate::graph::Graph;
use std::collections::VecDeque;
use std::time::Instant;

/// Finished visits kept for the live view. The full record arrives with the run; this is the
/// tail a poller needs to draw what just happened, and capping it is what stops a
/// 14 400-operation run answering every poll with its whole history.
pub const KEEP: usize = 256;

/// Answered operations between echoed lines. 1-in-25 is a line every ~2 minutes of a 22-hour
/// run and twice over a 49-visit one, which is the range this has to serve without a flag.
pub const ECHO_EVERY: usize = 25;

/// WHAT a cloud run is doing, as opposed to how far along it is (S-169).
///
/// The bring-up arm blocks in the fleet bring-up before the first operation exists — 198.3 s
/// with images cached, 244.2 s cold, measured on the compose fleet — and a sink armed only by
/// `Cloud::new` had nothing to say for any of it. So every poll answered `null`, which is also
/// what "no cloud run has started" answers, and the canvas could not tell a deploying fleet
/// from an idle host. This is the distinction, published rather than inferred.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Deploying,
    Running,
}

/// One operation the queue accepted that no device has answered yet — the fleet's current
/// work, and the only thing a live view can honestly draw as moving.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Active {
    pub node: usize,
    pub experiment: usize,
}

/// One visit a device finished, in the stamps it reported: the same three numbers
/// [`Completion`] carries, in simulated minutes.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Done {
    pub node: usize,
    /// Where the dots came from (S-165), so the live view can draw a leg the facility
    /// charged travel for instead of joining an experiment's visits in stamped order —
    /// which, at every converge, is a line no single plate travelled. Equal to `node` when
    /// the operation moved nothing, and then there is nothing to draw.
    pub from: usize,
    pub experiment: usize,
    pub arrival: f64,
    pub departure: f64,
    pub idle: f64,
}

/// A cloud run's progress as of now.
///
/// `graph` is present only when asked for. It is the one field a poller needs exactly once —
/// the facility does not change mid-run — and a 216-instrument edge matrix is ~370 kB, which
/// is not a thing to re-send every second.
#[derive(Debug, serde::Serialize)]
pub struct Snapshot {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graph: Option<Graph>,
    pub phase: Phase,
    /// REAL seconds since this phase began — the one number that moves while a bring-up is
    /// blocked, and therefore the only way a poller tells "still working" from "hung".
    pub elapsed_secs: f64,
    pub submitted: usize,
    pub completed: usize,
    pub refused: usize,
    pub active: Vec<Active>,
    pub done: Vec<Done>,
}

/// One run's record. Public so it can be tested without the global slot below.
pub struct Run {
    graph: Graph,
    phase: Phase,
    /// When the CURRENT phase began, not the run: the bring-up's minutes and the walk's
    /// seconds are different scales, and one clock spanning both would report a walk that had
    /// just started as four minutes old.
    since: Instant,
    submitted: usize,
    completed: usize,
    refused: usize,
    active: Vec<Active>,
    done: VecDeque<Done>,
}

impl Run {
    pub fn new(graph: &Graph) -> Self {
        Self::at(graph, Phase::Running)
    }

    /// A run whose facility is known and whose fleet is not up yet, so there is nothing to
    /// count and something to say anyway (S-169).
    pub fn deploying(graph: &Graph) -> Self {
        Self::at(graph, Phase::Deploying)
    }

    fn at(graph: &Graph, phase: Phase) -> Self {
        Self {
            graph: graph.clone(),
            phase,
            since: Instant::now(),
            submitted: 0,
            completed: 0,
            refused: 0,
            active: Vec::new(),
            done: VecDeque::new(),
        }
    }

    /// A task the queue ACCEPTED. Not one it refused: a post that failed never reached a
    /// device, so counting it would leave an operation in flight nothing will ever answer.
    pub fn submitted(&mut self, op: Operation) {
        self.submitted += 1;
        self.active.push(Active { node: op.node, experiment: op.experiment });
    }

    /// A device answered. A refusal is counted and drawn nowhere — no work happened, so there
    /// are no stamps, and a zero-length visit reads as an instrument that worked instantly.
    pub fn settled(&mut self, op: Operation, outcome: &Settled) {
        self.retire(op);
        match outcome {
            Settled::Done(done) => self.finish(op, done),
            Settled::Refused(_) => self.refused += 1,
        }
        self.echo();
    }

    pub fn snapshot(&self, graph: bool) -> Snapshot {
        Snapshot {
            graph: graph.then(|| self.graph.clone()),
            phase: self.phase,
            elapsed_secs: self.since.elapsed().as_secs_f64(),
            submitted: self.submitted,
            completed: self.completed,
            refused: self.refused,
            active: self.active.clone(),
            done: self.done.iter().copied().collect(),
        }
    }

    /// The operation is no longer in flight. Matched by `(node, experiment)` rather than by
    /// ticket because that is what the port hands back, and removed ONE at a time, so a
    /// converge group's several identical operations each clear exactly one slot.
    fn retire(&mut self, op: Operation) {
        let at = self
            .active
            .iter()
            .position(|a| a.node == op.node && a.experiment == op.experiment);
        if let Some(i) = at {
            self.active.remove(i);
        }
    }

    fn finish(&mut self, op: Operation, done: &Completion) {
        self.completed += 1;
        self.done.push_back(Done {
            node: op.node,
            from: op.from,
            experiment: op.experiment,
            arrival: done.arrival,
            departure: done.departure,
            idle: done.idle,
        });
        while self.done.len() > KEEP {
            self.done.pop_front();
        }
    }

    /// One line to STDERR every [`ECHO_EVERY`] answers, and always the first — which closes the
    /// CLI's measured 37 seconds of silence with no flag to remember. Keyed on answers rather
    /// than completions so an all-refusals run still says so.
    ///
    /// Stderr for `profiling`'s reason: `-p fixture >/dev/null` still shows it. Whole lines
    /// rather than one `\r`-rewritten line because this also lands in a server log — and, since
    /// S-171, in the [`crate::journal`] a Logs view reads, which only whole lines can serve.
    fn echo(&self) {
        let answered = self.completed + self.refused;
        if answered == 1 || answered.is_multiple_of(ECHO_EVERY) {
            crate::journal::say(format!(
                "fleet: {} visits done, {} refused, {} in flight",
                self.completed,
                self.refused,
                self.active.len()
            ));
        }
    }
}

// `SINK` and the five free functions that reach [`Run`] through it moved to `sink.rs` at
// S-169 — behaviour-preserving, and re-exported below, so `progress::arm` and
// `progress::snapshot` still resolve for every caller. This file crossed 250 lines when
// [`Phase`] arrived, and that was the seam the module doc already described.

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
