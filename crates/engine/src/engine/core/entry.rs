//! What an instrument's queue holds (ENGINE_PLAN 1.1, 2.2): an [`Entry`] is one job waiting at
//! one instrument. On a Single instrument it is one plate's step; on a Multi instrument it is
//! one experiment's converged group, counted once. A [`Job`] is the same thing before it has
//! reached a queue: routed, travelling, not yet in line.
//!
//! The [`EntryId`] is assigned when the entry JOINS a queue, from one run-wide counter
//! ([`EntryIds`]), so within any queue it is monotone in join time. It is the FIFO tie-break
//! every rule's pick falls back to (Q2).

/// An experiment's id (`DemandEvent::experiment_id`).
pub type ExpId = usize;

/// A graph node index.
pub type NodeId = usize;

/// A hash map keyed by the core's small integer keys (experiment ids, tickets, and tuples of
/// them), with a multiplicative hash instead of SipHash (rebuild slice 5b: the default hasher
/// was a top cost of a 5 000-experiment run). Nothing iterates one where order matters.
pub type Map<K, V> = std::collections::HashMap<K, V, std::hash::BuildHasherDefault<IdHasher>>;

/// Mixes each integer written into the state: `h = (h ^ x) * phi64`, rotated. Not for keys an
/// adversary picks; every key here is the run's own.
#[derive(Debug, Default, Clone, Copy)]
pub struct IdHasher(u64);

impl std::hash::Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|&b| self.write_u64(u64::from(b)));
    }

    fn write_u64(&mut self, x: u64) {
        self.0 = ((self.0 ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15)).rotate_left(26);
    }

    fn write_usize(&mut self, x: usize) {
        self.write_u64(x as u64);
    }

    fn write_u16(&mut self, x: u16) {
        self.write_u64(u64::from(x));
    }

    fn write_u8(&mut self, x: u8) {
        self.write_u64(u64::from(x));
    }
}

/// Join order: assigned at JOIN, monotone across the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntryId(pub u64);

/// The run's one join counter.
#[derive(Clone, Debug, Default)]
pub struct EntryIds(u64);

impl EntryIds {
    /// The next id, in join order.
    pub fn issue(&mut self) -> EntryId {
        let id = EntryId(self.0);
        self.0 += 1;
        id
    }
}

/// Why a plate is at an instrument. Trash has no queue (disposal is instantaneous, S-139), so it
/// is not a visit here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Visit {
    /// Out of storage, at the plate's own storage node (the one holding its slot).
    Retrieve,
    /// A planned processing step.
    Process,
    /// The planned measurement step.
    Measure,
    /// A pass back through the plate's storage node between two steps on one instrument (Q3).
    Park,
    /// Back into storage at the plate's own storage node.
    Return,
}

impl Visit {
    /// Retrieve, Park and Return happen at the plate's OWN storage node, where its slot is: they
    /// are never routed, and a failure there is waited out in place.
    pub fn pinned(self) -> bool {
        matches!(self, Visit::Retrieve | Visit::Park | Visit::Return)
    }
}

/// A routed job before it joins a queue. `step` is the plan step it serves (for a Retrieve,
/// Park or Return, the step it is heading to or came from). `plate` names the one plate it
/// carries, or is `None` for a Multi group, whose plates are the step's own. `from` is where
/// it travelled from to reach the queue (the leg `Operation::from` names for the live view).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Job {
    pub exp: ExpId,
    pub step: u16,
    pub visit: Visit,
    pub plate: Option<u16>,
    pub plates: u16,
    pub time_sensitive: bool,
    pub attempts: u8,
    pub from: NodeId,
}

/// The job a queue holds: a [`Job`] plus its join order, when it joined THIS queue, and its
/// minutes on THIS instrument.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
    pub id: EntryId,
    pub exp: ExpId,
    pub step: u16,
    pub visit: Visit,
    pub plate: Option<u16>,
    pub plates: u16,
    pub ready: f64,
    pub minutes: f64,
    pub time_sensitive: bool,
    pub attempts: u8,
    pub from: NodeId,
}

impl Job {
    /// The job joins a queue at `ready` as entry `id`, taking `minutes` there.
    pub fn enter(self, id: EntryId, ready: f64, minutes: f64) -> Entry {
        let Job { exp, step, visit, plate, plates, time_sensitive, attempts, from } = self;
        Entry { id, exp, step, visit, plate, plates, ready, minutes, time_sensitive, attempts, from }
    }
}

impl Entry {
    /// The job again, to be routed somewhere else after a failure at `at`: one more attempt,
    /// travelling from `at`.
    pub fn retry(&self, at: NodeId) -> Job {
        Job { attempts: self.attempts.saturating_add(1), from: at, ..self.job() }
    }

    /// The job this entry is, as it joined.
    pub fn job(&self) -> Job {
        let Entry { exp, step, visit, plate, plates, time_sensitive, attempts, from, .. } = *self;
        Job { exp, step, visit, plate, plates, time_sensitive, attempts, from }
    }

    pub fn pinned(&self) -> bool {
        self.visit.pinned()
    }
}
