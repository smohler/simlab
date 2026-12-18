//! Type pools and their prices, the measure the priced rules (prw, and the routers built on it)
//! rank experiments by.
//!
//! A POOL is a set of interchangeable instruments: the instruments of one class that may serve a
//! step naming one instrument type (`Node::serves`). On a lab that states no types a pool is a
//! class. A step that names no type is served by its whole class; one that names a type no
//! instrument declares, by the untyped instruments of its class. Two names served by the same
//! instruments are one pool. Retrievals and returns are work of the storage pool.
//!
//! The CLEARING TIME `W_k` of pool k is the mean, over its instruments that are up, of the rest of
//! the service (or repair) in progress plus the minutes queued and on their way there; when none
//! is up, over all of them (the rest of a repair counts). Its PRICE is `FLOOR + W_k / max W`, and
//! every price is 1 when no pool holds any work. An experiment's KEY is its remaining planned work
//! in each pool (`paths::work`, the not-yet-ready included) at these prices: work in an idle pool
//! counts little, work in the busiest pool counts in full.

use crate::engine::core::entry::Map;
use crate::engine::core::{ExpId, ExpView, Experiments, LabState, NodeId};
use std::cell::RefCell;
use crate::graph::{same_type, Graph, NodeCapacity, NodeTraits, STORAGE_TRAITS};
use crate::paths::work;

/// The price of work in a pool that holds none while another does: small, never zero.
pub const FLOOR: f64 = 0.05;

/// Every pool of a lab, and which pool serves a step of each class and type.
#[derive(Debug, Clone, Default)]
pub struct Pools {
    /// Each pool's instruments, in node-id order.
    members: Vec<Vec<NodeId>>,
    /// `(class, the type a step names, its pool)`; `None` is a step that names none.
    named: Vec<(NodeTraits, Option<String>, usize)>,
    /// Per class, the pool of a step naming a type no instrument declares (its untyped instruments).
    untyped: Vec<(NodeTraits, usize)>,
}

impl Pools {
    pub fn new(graph: &Graph) -> Self {
        let mut pools = Self::default();
        for n in graph.nodes.iter().filter(|n| n.traits.capacity != NodeCapacity::Trash) {
            pools.name(graph, n.traits, None);
            pools.name(graph, n.traits, n.instrument_type.as_deref());
            if n.instrument_type.is_none() && !pools.untyped.iter().any(|(c, _)| *c == n.traits) {
                let members = graph.nodes.iter().filter(|m| m.traits == n.traits && m.instrument_type.is_none()).map(|m| m.id).collect();
                let pool = pools.intern(members);
                pools.untyped.push((n.traits, pool));
            }
        }
        pools
    }

    fn name(&mut self, graph: &Graph, class: NodeTraits, kind: Option<&str>) {
        if self.lookup(class, kind).is_some() {
            return;
        }
        let members = graph.nodes.iter().filter(|n| n.traits == class && n.serves(kind)).map(|n| n.id).collect();
        let pool = self.intern(members);
        self.named.push((class, kind.map(str::to_owned), pool));
    }

    fn intern(&mut self, members: Vec<NodeId>) -> usize {
        self.members.iter().position(|m| *m == members).unwrap_or_else(|| {
            self.members.push(members);
            self.members.len() - 1
        })
    }

    fn lookup(&self, class: NodeTraits, kind: Option<&str>) -> Option<usize> {
        let same = |t: &Option<String>| match (t.as_deref(), kind) {
            (None, None) => true,
            (Some(a), Some(b)) => same_type(a, b),
            _ => false,
        };
        self.named.iter().find(|(c, t, _)| *c == class && same(t)).map(|&(.., p)| p)
    }

    /// The pool that serves a step of `class` naming `kind`; `None` when the lab has no such class.
    pub fn of(&self, class: NodeTraits, kind: Option<&str>) -> Option<usize> {
        let untyped = || self.untyped.iter().find(|(c, _)| *c == class).map(|&(_, p)| p);
        self.lookup(class, kind).or_else(untyped)
    }

    /// How many pools there are.
    pub fn len(&self) -> usize {
        self.members.len()
    }

    /// Pool `pool`'s instruments, in node-id order.
    #[cfg(test)]
    pub fn members(&self, pool: usize) -> &[NodeId] {
        &self.members[pool]
    }

    /// The experiment's remaining planned work in each pool, by pool.
    pub fn remaining(&self, v: &ExpView) -> Vec<f64> {
        let (plan, done) = (&v.plan, &v.progress);
        let mut left = vec![0.0; self.len()];
        for (i, s) in plan.steps.iter().enumerate() {
            if let Some(p) = self.of(s.class, s.instrument_type.as_deref()) {
                left[p] += work::step_remaining(plan, done, i);
            }
        }
        if let Some(p) = self.of(STORAGE_TRAITS, None) {
            left[p] += work::ends_remaining(plan, done);
        }
        left
    }

    /// Every pool's clearing time `W_k` at `now`.
    pub fn clearing(&self, lab: &LabState, now: f64) -> Vec<f64> {
        self.members.iter().map(|m| clearing_time(m, lab, now)).collect()
    }

    /// Every pool's price at `now`.
    pub fn prices(&self, lab: &LabState, now: f64) -> Prices<'_> {
        let w = self.clearing(lab, now);
        let max = w.iter().copied().fold(0.0, f64::max);
        let price = w.iter().map(|&w| if max > 0.0 { FLOOR + w / max } else { 1.0 }).collect();
        Prices { pools: self, price }
    }
}

/// The mean over the up instruments of `members` (all of them when none is up) of the minutes
/// until each has done what it holds.
fn clearing_time(members: &[NodeId], lab: &LabState, now: f64) -> f64 {
    let servers = &lab.servers.list;
    let up: Vec<NodeId> = members.iter().copied().filter(|&n| !servers[n].is_down()).collect();
    let over = if up.is_empty() { members } else { &up };
    let held: f64 = over.iter().map(|&n| servers[n].residual(now) + servers[n].pending_minutes()).sum();
    if over.is_empty() { 0.0 } else { held / over.len() as f64 }
}

/// The pools' prices at one instant.
#[derive(Debug, Clone)]
pub struct Prices<'a> {
    pools: &'a Pools,
    price: Vec<f64>,
}

impl Prices<'_> {
    /// The price of work in pool `pool`.
    #[cfg(test)]
    pub fn of(&self, pool: usize) -> f64 {
        self.price[pool]
    }

    /// The price of a step of `class` naming `kind` (1, the dearest, for a class the lab lacks:
    /// a step nobody may serve is refused before a run).
    pub fn step(&self, class: NodeTraits, kind: Option<&str>) -> f64 {
        self.pools.of(class, kind).map_or(1.0, |p| self.price[p])
    }

    /// Remaining work by pool (`Pools::remaining`) at these prices.
    pub fn priced(&self, remaining: &[f64]) -> f64 {
        remaining.iter().zip(&self.price).map(|(r, p)| r * p).sum()
    }

    /// The experiment's key: its remaining planned work in each pool at these prices.
    pub fn key(&self, v: &ExpView) -> f64 {
        let (plan, done) = (&v.plan, &v.progress);
        let at = |i: usize| {
            let left = work::step_remaining(plan, done, i);
            if left > 0.0 { left * self.step(plan.steps[i].class, plan.steps[i].instrument_type.as_deref()) } else { 0.0 }
        };
        let ends = work::ends_remaining(plan, done);
        (0..plan.steps.len()).map(at).sum::<f64>() + if ends > 0.0 { ends * self.step(STORAGE_TRAITS, None) } else { 0.0 }
    }
}

/// The keys of one decision: each experiment's key at these prices, worked out once when first
/// asked (a decision reads the keys of every entry queued at every candidate).
pub struct Keys<'a> {
    prices: Prices<'a>,
    exps: &'a Experiments,
    known: RefCell<Map<ExpId, f64>>,
}

impl<'a> Keys<'a> {
    pub fn new(prices: Prices<'a>, exps: &'a Experiments) -> Self {
        Self { prices, exps, known: RefCell::new(Map::default()) }
    }

    /// Experiment `exp`'s key.
    pub fn of(&self, exp: ExpId) -> f64 {
        if let Some(&k) = self.known.borrow().get(&exp) {
            return k;
        }
        let k = self.prices.key(self.exps.get(exp));
        self.known.borrow_mut().insert(exp, k);
        k
    }

    /// The prices the keys are taken at.
    pub fn prices(&self) -> &Prices<'a> {
        &self.prices
    }
}
