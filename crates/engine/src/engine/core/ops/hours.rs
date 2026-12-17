//! HOURS per instrument (issue #25), and after hours. Outside the lab's hours nobody starts a new
//! experiment, but one already under way (`Core::begun`) runs on: the lab's automation carries a
//! started experiment through its later steps overnight, as a staffed lab's robots do. An
//! instrument that states hours of its own keeps them for every experiment, under way or not.
//! An instrument that states its own `hours` starts work only
//! inside them; every other instrument keeps the lab's (`Parameters::hours`), exactly as
//! before. Outside its hours a waiting instrument is woken at its next opening by a
//! `Kind::Open(node)`; a service in progress runs on, and a step HELD in place (`hold.rs`) starts
//! all the same, since its plate is already in the instrument.
//!
//! An instrument that FINISHES within its hours (`finish_in_hours`) starts an entry only when its
//! planned minutes, and any setup it would pay first (`setup.rs`), end before the instrument
//! closes: the rule picks among the entries that fit,
//! and when none does the instrument waits for its next opening. A step longer than a whole
//! spell could never fit, so it may start whenever the instrument is open, which is stated
//! rather than leaving it waiting forever. The planned minutes are the plan's (a drawn time's
//! mean), so a drawn time may still overrun by its spread.

use super::super::entry::{ExpId, NodeId};
use super::super::events::Kind;
use super::super::state::Core;
use crate::parameters::Hours;

/// Slack for "ends by the close": far below a step, far above rounding.
const EPS: f64 = 1e-6;

impl Core<'_> {
    /// The hours `node` may start work in: its own, else the lab's.
    pub(in super::super) fn hours_of(&self, node: NodeId) -> Hours {
        self.graph.nodes[node].ops.hours.unwrap_or(self.layout.hours)
    }

    /// The hours `node` may start a step of experiment `exp` in: none at all on an instrument that
    /// keeps the lab's hours once `exp` is under way, else `hours_of`.
    pub(in super::super) fn start_hours(&self, node: NodeId, exp: ExpId) -> Hours {
        self.graph.nodes[node].ops.start_hours(self.layout.hours, self.begun.contains_key(&exp))
    }

    /// Closed, `node` may still start a step of an experiment under way.
    pub(in super::super) fn runs_on(&self, node: NodeId) -> bool {
        self.graph.nodes[node].ops.keeps_lab_hours() && self.servers.list[node].queue.iter().any(|e| self.begun.contains_key(&e.exp))
    }

    /// The indices of `node`'s queue it may start now: every one (after hours, every one of an
    /// experiment under way), or for an instrument that finishes within its hours, those that end
    /// before it closes (or could never fit).
    pub(in super::super) fn startable(&self, node: NodeId) -> Vec<usize> {
        let queue = &self.servers.list[node].queue;
        if !self.graph.nodes[node].ops.finish_in_hours {
            let open = self.hours_of(node).is_open(self.now);
            return (0..queue.len()).filter(|&i| open || self.begun.contains_key(&queue[i].exp)).collect();
        }
        let hours = self.hours_of(node);
        let (close, span, setup) = (hours.close_after(self.now), hours.span(), self.setup_due(node));
        let fits = |m: f64| self.now + setup + m <= close + EPS || setup + m > span;
        (0..queue.len()).filter(|&i| fits(queue[i].minutes)).collect()
    }

    /// `node` has someone waiting and can start nothing now: it is woken at `t`, once.
    pub(in super::super) fn reopen(&mut self, node: NodeId, t: f64) {
        if self.opening[node] != t {
            self.opening[node] = t;
            self.events.push(t, Kind::Open(node));
        }
    }

    /// When `node` may next try: now's spell is over for it, so its next opening after the close.
    pub(in super::super) fn after_close(&self, node: NodeId) -> f64 {
        let hours = self.hours_of(node);
        hours.next_open(hours.close_after(self.now))
    }
}
