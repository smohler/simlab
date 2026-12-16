//! Storage: the slot pool and the admission gate (ENGINE_PLAN 1.1, 2.1).
//!
//! [`Slots`] are the storage positions, `storage_capacity` per storage node, tracked live per
//! node. A slot is taken per plate at admission (the engine routes each plate's Retrieve over
//! [`Slots::free_nodes`]) and released per plate, at that plate's return or disposal. A release
//! on a node with no slot taken panics, so the pool can never count more than it holds.
//!
//! The [`Gate`] holds the BACKLOG (experiments that have arrived and are not admitted) and
//! answers "who enters next". Its semantics, stated in the docs:
//!
//! - **Head-of-line, no backfill.** The rule picks from the backlog; that pick is COMMITTED.
//!   If its plates do not fit the free slots, the gate blocks until they do, even when a
//!   smaller experiment behind it would fit. The rule is asked again only after its last
//!   answer has been admitted.
//! - **An experiment larger than the whole facility** can never fit, so it is admitted when
//!   nothing else is in the system. It takes every slot, and its remaining plates are OWED
//!   slots: each slot one of its own plates releases goes to an owed plate, and nothing else
//!   is admitted until none is owed.
//! - **The barrier.** `may` (the session's `may_admit`) is asked first, every time.

use super::entry::{ExpId, NodeId};

/// Storage positions, per storage node.
#[derive(Debug, Clone)]
pub struct Slots {
    nodes: Vec<NodeId>,
    free: Vec<usize>,
    /// What each node holds: `storage_capacity`, or the instrument's own `holds` (issue #37).
    cap: Vec<usize>,
    free_total: usize,
}

impl Slots {
    /// `per_node` slots on each of `nodes`, all free.
    pub fn new(nodes: Vec<NodeId>, per_node: usize) -> Self {
        let cap = vec![per_node; nodes.len()];
        Self::sized(nodes, cap)
    }

    /// `cap[i]` slots on `nodes[i]`, all free.
    pub fn sized(nodes: Vec<NodeId>, cap: Vec<usize>) -> Self {
        assert_eq!(nodes.len(), cap.len(), "one capacity per storage node");
        Self { free_total: cap.iter().sum(), free: cap.clone(), nodes, cap }
    }

    pub fn total(&self) -> usize {
        self.cap.iter().sum()
    }

    pub fn free(&self) -> usize {
        self.free_total
    }

    pub fn in_use(&self) -> usize {
        self.total() - self.free_total
    }

    /// The storage nodes with a free slot, in node-id order of `nodes`.
    pub fn free_nodes(&self) -> Vec<NodeId> {
        self.nodes.iter().zip(&self.free).filter(|(_, f)| **f > 0).map(|(&n, _)| n).collect()
    }

    /// The free slots on the storage nodes `may` allows.
    pub fn free_where(&self, may: impl Fn(NodeId) -> bool) -> usize {
        self.nodes.iter().zip(&self.free).filter(|(n, _)| may(**n)).map(|(_, f)| f).sum()
    }

    /// One slot at `node`. Panics if `node` has none free.
    pub fn take(&mut self, node: NodeId) {
        let i = self.at(node);
        assert!(self.free[i] > 0, "storage node {node} has no free slot");
        self.free[i] -= 1;
        self.free_total -= 1;
    }

    /// A plate leaves its slot at `node`. Panics if no slot there is taken.
    pub fn release(&mut self, node: NodeId) {
        let i = self.at(node);
        assert!(self.free[i] < self.cap[i], "storage node {node} released a slot it never gave");
        self.free[i] += 1;
        self.free_total += 1;
    }

    fn at(&self, node: NodeId) -> usize {
        self.nodes.iter().position(|&n| n == node).unwrap_or_else(|| panic!("node {node} is not a storage node"))
    }
}

/// An admitted experiment: how many of its plates take a slot now, and how many are owed one
/// (only an experiment larger than the facility is owed any).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Admission {
    pub exp: ExpId,
    pub slotted: usize,
    pub owed: usize,
}

/// What the gate asks: each experiment's plate count, the rule's pick (an index into the
/// backlog, given the free slots), the barrier (given how many are in the system), and the free
/// slots an experiment may use at most (its zone's, issue #30; for a workcell zone, the most one
/// copy under its batch limit offers, `cells`; `usize::MAX`: any).
pub struct Asks<'a> {
    pub plates: &'a dyn Fn(ExpId) -> usize,
    pub pick: &'a mut dyn FnMut(&[ExpId], usize) -> usize,
    pub may: &'a dyn Fn(usize) -> bool,
    pub room: &'a dyn Fn(ExpId) -> usize,
}

/// The backlog, the committed pick, the owed plates, and how many are admitted and unfinished.
#[derive(Debug, Clone, Default)]
pub struct Gate {
    backlog: Vec<ExpId>,
    committed: Option<ExpId>,
    owed: Option<(ExpId, usize)>,
    in_system: usize,
}

impl Gate {
    /// `exp` arrived: it joins the backlog, in arrival order.
    pub fn arrive(&mut self, exp: ExpId) {
        self.backlog.push(exp);
    }

    pub fn backlog(&self) -> &[ExpId] {
        &self.backlog
    }

    pub fn in_system(&self) -> usize {
        self.in_system
    }

    /// The next admission, if one can happen now. The engine takes `slotted` slots for it at
    /// once and calls again until `None`.
    pub fn next(&mut self, slots: &Slots, asks: &mut Asks) -> Option<Admission> {
        if self.backlog.is_empty() || self.owed.is_some() || !(asks.may)(self.in_system) {
            return None;
        }
        let exp = self.commit(slots.free(), asks);
        let (n, free) = ((asks.plates)(exp), slots.free().min((asks.room)(exp)));
        let oversized = n > slots.total() && self.in_system == 0;
        if n > free && !oversized {
            return None;
        }
        self.admit(exp);
        let admission = Admission { exp, slotted: n.min(free), owed: n.saturating_sub(free) };
        self.owed = (admission.owed > 0).then_some((exp, admission.owed));
        Some(admission)
    }

    /// A plate released its slot at `node`. If a plate is owed one, it takes it at once and the
    /// answer names its experiment; otherwise the slot is free.
    pub fn release(&mut self, slots: &mut Slots, node: NodeId) -> Option<ExpId> {
        slots.release(node);
        let (exp, owed) = self.owed?;
        slots.take(node);
        self.owed = (owed > 1).then_some((exp, owed - 1));
        Some(exp)
    }

    /// An admitted experiment finished.
    pub fn leave(&mut self) {
        self.in_system = self.in_system.checked_sub(1).expect("an experiment left that was never admitted");
    }

    /// The committed pick, asking the rule only when there is none.
    fn commit(&mut self, free: usize, asks: &mut Asks) -> ExpId {
        if let Some(exp) = self.committed {
            return exp;
        }
        let i = (asks.pick)(&self.backlog, free);
        let exp = *self.backlog.get(i).unwrap_or_else(|| panic!("an admission pick {i} outside a backlog of {}", self.backlog.len()));
        self.committed = Some(exp);
        exp
    }

    fn admit(&mut self, exp: ExpId) {
        self.backlog.retain(|&e| e != exp);
        self.committed = None;
        self.in_system += 1;
    }
}
