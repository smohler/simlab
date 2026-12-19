//! The day as a PROBLEM: what any timetable of it must satisfy, before anyone plans it.
//!
//! **Operations.** Each is one entry a timetable places ([`Key`]): a plate's retrieval from
//! storage, a step on one plate (a single-plate instrument) or on its whole group (a multi-plate
//! one), and a plate's return. Each runs on ONE of its eligible instruments, for its minutes
//! there ([`Op::on`]), at most one at a time per instrument, never before its release (the
//! experiment's arrival, or a step's declared release).
//!
//! **Precedence** ([`Op::after`]). The engine releases a step for all its plates at once, at the
//! instant its last condition is met: so each of its operations follows every operation that
//! comes just before it in the chain of ANY of its plates (that plate's previous step, or its
//! retrieval), and every operation of each step it depends on. Only the plates an operation
//! carries travel to it: after the operation just before it in one of ITS plates' chains it
//! starts no earlier than that end plus the transit between the two instruments
//! ([`After::travel`], [`Problem::transit`]: none on one instrument, `within` on one bench,
//! `between` across benches); after any other it starts no earlier than that end. Without the
//! sync edges a timetable deadlocks in execution: an instrument waits for an operation whose
//! step cannot be released until that instrument has served another.
//!
//! **Storage.** A plate's retrieval may use any storage node; its return goes back to the node
//! of its retrieval, where its slot is ([`Op::home`]). A park (a pass back through storage the
//! engine makes between two steps on one instrument) is not an operation: it is the engine's,
//! not the plan's. A discarded plate has no return (disposal takes no time). How many plates
//! storage holds is the admission gate's to enforce, not a constraint here.
//!
//! **A re-plan** starts at [`Problem::now`] from the run's state ([`Status`]): an operation
//! finished or running is FIXED (its instrument, start and end), one queued or travelling is
//! BOUND to its instrument, one a failure moved off its instrument stands AT that node (free to
//! place, after the transit from there), and each instrument that is down stays unavailable until its repair
//! ([`Problem::down`]). A day planned at its start has none of these.
//!
//! The answer is a `Timetable`; [`Problem::check`](crate::check) says whether it satisfies all
//! of the above.

use crate::timetable::Key;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// A predecessor of an operation: `op` (an index into [`Problem::ops`]) ends first, and when
/// `travel`, a plate goes from its instrument to this one, so the transit between them counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct After {
    pub op: usize,
    pub travel: bool,
}

/// Where an operation stands when the problem is posed.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum Status {
    /// Free to place: any eligible instrument, any time from its release on.
    #[default]
    Open,
    /// Free to place, but its plates stand at this node, away from its predecessors' instruments
    /// (a failure there moved it): it starts no earlier than the instant plus the transit from there.
    At(usize),
    /// Queued at, or travelling to, this instrument: it stays there.
    Bound(usize),
    /// Finished or running: on `node` from `start` to `end` (a running one's expected end).
    Fixed { node: usize, start: f64, end: f64 },
}

/// One operation: see the module header.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Op {
    pub key: Key,
    /// Each eligible instrument (node id, ascending) and the operation's minutes there.
    pub on: Vec<(usize, f64)>,
    /// It starts no earlier than this minute.
    pub release: f64,
    pub after: Vec<After>,
    /// It must run on the instrument of this operation (a plate's return, at its retrieval's node).
    pub home: Option<usize>,
    #[serde(default)]
    pub status: Status,
}

impl Op {
    /// Its minutes on `node`, if `node` may serve it.
    pub fn minutes(&self, node: usize) -> Option<f64> {
        self.on.iter().find(|(n, _)| *n == node).map(|&(_, m)| m)
    }

    /// The instrument its state already gives it, if any.
    pub fn pinned_to(&self) -> Option<usize> {
        match self.status {
            Status::Open | Status::At(_) => None,
            Status::Bound(n) | Status::Fixed { node: n, .. } => Some(n),
        }
    }
}

/// A day, or the rest of one, to plan: see the module header.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Problem {
    /// The instant it is posed (0 for a day planned at its start).
    pub now: f64,
    /// Each node's bench, by node id.
    pub benches: Vec<usize>,
    /// Transit between two instruments on one bench, and across benches.
    pub within: f64,
    pub between: f64,
    pub ops: Vec<Op>,
    /// Instruments down when it is posed, and the minute each is repaired.
    pub down: BTreeMap<usize, f64>,
}

impl Problem {
    /// The transit from node `from` to node `to`: none on one instrument, `within` on one bench,
    /// `between` across benches (the engine's `Graph::edge_weight`).
    pub fn transit(&self, from: usize, to: usize) -> f64 {
        if from == to {
            0.0
        } else if self.benches[from] == self.benches[to] {
            self.within
        } else {
            self.between
        }
    }

    /// Each operation's index, by key.
    pub fn index(&self) -> HashMap<Key, usize> {
        self.ops.iter().enumerate().map(|(i, o)| (o.key, i)).collect()
    }

    /// The operations of experiment `exp`, as indices.
    pub fn of(&self, exp: usize) -> Vec<usize> {
        (0..self.ops.len()).filter(|&i| self.ops[i].key.exp == exp).collect()
    }

    /// `op` is posed at `now` already on `node` from `start`, ending at `end`.
    pub fn fix(&mut self, op: usize, node: usize, start: f64, end: f64) {
        self.ops[op].status = Status::Fixed { node, start, end };
    }

    /// `op` is queued at or on its way to `node`.
    pub fn bind(&mut self, op: usize, node: usize) {
        self.ops[op].status = Status::Bound(node);
    }

    /// When `node` is next free to start an open operation: [`Problem::frees`]'s.
    pub fn free_from(&self, node: usize) -> f64 {
        self.frees()[node]
    }

    /// When each node is next free to start an open operation, by node id: from the instant the
    /// problem is posed, after its repair and after every fixed operation on it.
    pub fn frees(&self) -> Vec<f64> {
        let mut free = vec![self.now; self.benches.len()];
        self.down.iter().for_each(|(&n, &until)| free[n] = free[n].max(until));
        for o in &self.ops {
            if let Status::Fixed { node, end, .. } = o.status {
                free[node] = free[node].max(end);
            }
        }
        free
    }
}

/// A planner: given a problem, and perhaps a timetable to start from (the plan being revised),
/// the timetable it answers with, within `budget`. A planner that cannot use the time returns
/// at once.
pub trait Planner {
    fn plan(&self, problem: &Problem, start: Option<&crate::Timetable>, budget: Budget) -> crate::Timetable;
}

/// How long a planner may take: a wall-clock allowance (wasm has no clock of its own to read
/// it by, so a planner there treats it as advice).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Budget {
    pub seconds: f64,
}
