//! The books the fair-share rules keep (rebuild slice 8): one [`Lane`] per contested resource,
//! which is each instrument's queue and, under the key [`GATE`], the storage gate.
//!
//! A lane knows who is BACKLOGGED on it (a client is an experiment; it is backlogged while it has
//! an entry queued or in service there, counted from `on_enqueue` to `on_complete` or
//! `on_withdraw`), their total tickets, one number per client (`value`: stride's pass, cfs's
//! vruntime, wfq's last finish tag) and the lane's own virtual `clock` (stride's global pass,
//! cfs's min_vruntime, wfq's V). What the numbers MEAN, and how they move, is each rule's own;
//! this file only keeps the ledger honest: nothing here moves except through a hook that reports
//! something that happened (audit P12), and a client that leaves keeps its place (`remain`).
//!
//! Q7: a Multi instrument serves an experiment's converged group as ONE entry, so a batch is one
//! backlog count and one charge, in the real minutes it held the instrument.

use crate::engine::core::entry::Map;
use crate::engine::core::{Entry, EntryId, ExpId, ExpView, NodeId};
use crate::scheduler::Served;
use std::collections::HashMap;

/// The storage gate's lane key: no instrument has this id.
pub const GATE: NodeId = NodeId::MAX;

/// An experiment's shares: its tickets, at least one. A file that declares none is refused by
/// name (`inputs::reads`), and a generated run draws them, so the floor only keeps a zero
/// declared ticket count from dividing by zero (that client is served as if it held one).
pub fn tickets(v: &ExpView) -> f64 {
    f64::from(v.tickets.unwrap_or(1).max(1))
}

/// How a client met a lane when it became backlogged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entered {
    /// Never seen on this lane before.
    Fresh,
    /// Seen before, and had none waiting (it left, and has come back).
    Woke,
    /// Already backlogged: one more entry of the same client.
    Present,
}

#[derive(Debug, Default, Clone, Copy)]
struct Client {
    count: u32,
    tickets: f64,
    value: f64,
    remain: f64,
    known: bool,
}

/// One resource's ledger.
#[derive(Clone, Debug, Default)]
pub struct Lane {
    /// The lane's virtual time. Its rule moves it.
    pub clock: f64,
    at: f64,
    weight: f64,
    clients: Map<ExpId, Client>,
    active: Vec<ExpId>,
}

impl Lane {
    /// `exp` (holding `tickets`) has one more entry here.
    pub fn enter(&mut self, exp: ExpId, tickets: f64) -> Entered {
        let c = self.clients.entry(exp).or_default();
        let known = std::mem::replace(&mut c.known, true);
        c.tickets = tickets;
        c.count += 1;
        if c.count > 1 {
            return Entered::Present;
        }
        self.weight += tickets;
        self.active.push(exp);
        if known { Entered::Woke } else { Entered::Fresh }
    }

    /// One of `exp`'s entries is gone. When it was the last, the client keeps its distance from
    /// the clock (`remain`) for its return, and stops counting toward the backlog's tickets.
    pub fn exit(&mut self, exp: ExpId) {
        let Some(c) = self.clients.get_mut(&exp).filter(|c| c.count > 0) else { return };
        c.count -= 1;
        if c.count > 0 {
            return;
        }
        c.remain = c.value - self.clock;
        self.weight -= c.tickets;
        self.active.retain(|&e| e != exp);
    }

    /// GPS virtual time: V advances in real time at 1 / (the backlogged tickets), and holds while
    /// nobody is backlogged. Called with the instant of each event, before the event is booked.
    pub fn advance(&mut self, now: f64) {
        if self.weight > 0.0 && now > self.at {
            self.clock += (now - self.at) / self.weight;
        }
        self.at = self.at.max(now);
    }

    pub fn value(&self, exp: ExpId) -> f64 {
        self.clients.get(&exp).map_or(0.0, |c| c.value)
    }

    pub fn set(&mut self, exp: ExpId, value: f64) {
        self.clients.entry(exp).or_default().value = value;
    }

    pub fn add(&mut self, exp: ExpId, delta: f64) {
        self.set(exp, self.value(exp) + delta);
    }

    /// Where `exp` stood against the clock when its last entry left.
    pub fn remain(&self, exp: ExpId) -> f64 {
        self.clients.get(&exp).map_or(0.0, |c| c.remain)
    }

    pub fn tickets_of(&self, exp: ExpId) -> f64 {
        self.clients.get(&exp).map_or(1.0, |c| c.tickets)
    }

    /// The tickets of everyone backlogged.
    pub fn weight(&self) -> f64 {
        self.weight
    }

    /// The least `value` among the backlogged clients.
    pub fn least(&self) -> Option<f64> {
        self.active.iter().map(|&e| self.value(e)).min_by(f64::total_cmp)
    }
}

/// Every lane of a run.
#[derive(Clone, Debug, Default)]
pub struct Lanes(Map<NodeId, Lane>);

impl Lanes {
    pub fn lane(&mut self, node: NodeId) -> &mut Lane {
        self.0.entry(node).or_default()
    }

    /// `exp`'s value on `node`'s lane (0 for a lane or client not yet seen).
    pub fn value(&self, node: NodeId, exp: ExpId) -> f64 {
        self.0.get(&node).map_or(0.0, |l| l.value(exp))
    }
}

/// Did the entry `served` describes leave its lane? A service that was REFUSED (`performed`
/// false) is not a turn and is not charged; the entry is gone from the lane unless it is pinned to
/// its storage node, where it rejoins the same queue under the same id (`failure::retry`), so a
/// pinned refusal changes nothing. (A pinned entry refused `MAX_ATTEMPTS` times is abandoned, and
/// the engine reports that as `on_withdraw`, so it leaves the lane then.)
pub fn leaves(served: &Served) -> bool {
    served.performed || !served.entry.pinned()
}

// The round-robin turn book (rebuild slice 9). When each instrument last finished a step of each
// experiment: a queue ordered by [`Turns::tail`] is a CIRCULAR FIFO with a one-step quantum, a job
// that just had a turn rejoining behind everyone already waiting. roundrobin, multilevel's top
// class and mlfq's equal levels all take turns this way (slice 6 wrote it inside roundrobin;
// slice 9 moved it here, behaviour-preserving).

#[derive(Clone, Debug, Default)]
pub struct Turns {
    last_end: HashMap<(NodeId, ExpId), f64>,
}

impl Turns {
    /// A step ended. A refused service is not a turn, so it does not move the experiment to the
    /// tail.
    pub fn record(&mut self, served: &Served) {
        if served.performed {
            self.last_end.insert((served.node, served.entry.exp), served.end);
        }
    }

    /// When `entry` joins the tail of `node`'s circular queue: the later of when it joined and
    /// when this instrument last finished a step of its experiment.
    pub fn tail(&self, node: NodeId, entry: &Entry) -> f64 {
        let served = self.last_end.get(&(node, entry.exp)).copied().unwrap_or(f64::NEG_INFINITY);
        entry.ready.max(served)
    }

    /// The index of the waiting entry with the least `(rank, tail, id)`: the best rank first, and
    /// inside a rank the circular FIFO when `circular(rank)`, else plain FIFO by join time.
    pub fn pick(&self, node: NodeId, waiting: &[Entry], rank: impl Fn(&Entry) -> u8, circular: impl Fn(u8) -> bool) -> usize {
        assert!(!waiting.is_empty(), "a choice among nothing");
        let key = |e: &Entry| {
            let r = rank(e);
            (r, if circular(r) { self.tail(node, e) } else { e.ready }, e.id)
        };
        let order = |a: &(u8, f64, EntryId), b: &(u8, f64, EntryId)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2));
        (1..waiting.len()).fold(0, |best, i| if order(&key(&waiting[i]), &key(&waiting[best])).is_lt() { i } else { best })
    }
}
