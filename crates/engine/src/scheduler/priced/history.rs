//! What ldr learns from a run's commit hooks: each experiment's entries out at instruments, what
//! joined each pool lately, the realised over planned minutes each pool's services took, when the
//! service in progress at each instrument started, and which experiments are under way.

use super::pools::Pools;
use crate::engine::core::entry::Map;
use crate::engine::core::{Entry, EntryId, ExpId, ExpView, NodeId, Server, ServerState};
use crate::graph::{Graph, STORAGE_TRAITS};
use crate::scheduler::Served;
use std::collections::{HashSet, VecDeque};

/// How many joins per pool the overtaking rate is measured on, and realised over planned ratios kept.
pub const WINDOW: usize = 256;
/// Below this many observations above a service's elapsed share, its planned remainder is used.
pub const FEW: usize = 8;

/// An experiment's entry out at an instrument (queued or in service), a storage visit apart.
#[derive(Debug, Clone, Copy)]
pub struct Out {
    pub id: EntryId,
    pub node: NodeId,
    pub step: u16,
    pub minutes: f64,
    pub started: Option<f64>,
}

/// An entry that joined a pool's queues: when, and its experiment's remaining work by pool then.
#[derive(Debug, Clone)]
pub struct Joined {
    pub at: f64,
    pub remaining: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct History {
    pub out: Map<ExpId, Vec<Out>>,
    pub joined: Vec<VecDeque<Joined>>,
    ratios: Vec<VecDeque<f64>>,
    busy: Vec<Option<(f64, f64)>>,
    begun: HashSet<ExpId>,
    /// Each node's own pool (its class and type), for its ratios.
    pools: Vec<Option<usize>>,
    /// When the session opened: the start of the window while it is not full.
    pub opened: f64,
}

impl History {
    pub fn new(pools: &Pools, graph: &Graph, opened: f64) -> Self {
        let own = graph.nodes.iter().map(|n| pools.of(n.traits, n.instrument_type.as_deref())).collect();
        let n = pools.len();
        Self { out: Map::default(), joined: vec![VecDeque::new(); n], ratios: vec![VecDeque::new(); n], busy: vec![None; graph.nodes.len()], begun: HashSet::new(), pools: own, opened }
    }

    /// `entry` joined `at`'s queue: out, and a join of its step's pool.
    pub fn joined(&mut self, entry: &Entry, at: NodeId, exp: &ExpView, pools: &Pools) {
        if !entry.pinned() {
            let out = Out { id: entry.id, node: at, step: entry.step, minutes: entry.minutes, started: None };
            self.out.entry(entry.exp).or_default().push(out);
        }
        let step = (!entry.pinned()).then(|| &exp.plan.steps[usize::from(entry.step)]);
        let pool = step.map_or(pools.of(STORAGE_TRAITS, None), |s| pools.of(s.class, s.instrument_type.as_deref()));
        if let Some(log) = pool.and_then(|p| self.joined.get_mut(p)) {
            push(log, Joined { at: entry.ready, remaining: pools.remaining(exp) }, WINDOW);
        }
    }

    pub fn started(&mut self, entry: &Entry, at: NodeId, now: f64) {
        self.busy[at] = Some((now, entry.minutes));
        self.begun.insert(entry.exp);
        let out = self.out.get_mut(&entry.exp).and_then(|o| o.iter_mut().find(|o| o.id == entry.id));
        out.into_iter().for_each(|o| o.started = Some(now));
    }

    /// A service ended: its entry is no longer out, and a performed one's ratio is kept.
    pub fn ended(&mut self, s: &Served) {
        self.busy[s.node] = None;
        self.withdrawn(&s.entry);
        let ratios = self.pools[s.node].and_then(|p| self.ratios.get_mut(p));
        if let (true, Some(log)) = (s.performed && s.entry.minutes > 0.0 && !s.entry.pinned(), ratios) {
            push(log, s.minutes / s.entry.minutes, WINDOW);
        }
    }

    pub fn withdrawn(&mut self, entry: &Entry) {
        if let Some(out) = self.out.get_mut(&entry.exp) {
            out.retain(|o| o.id != entry.id);
        }
    }

    pub fn left(&mut self, exp: ExpId) {
        self.out.remove(&exp);
        self.begun.remove(&exp);
    }

    pub fn under_way(&self, exp: ExpId) -> bool {
        self.begun.contains(&exp)
    }

    /// The minutes until `server` (node `node`) can start something new, as the rule can know it: a
    /// repair's rest, and for a service the mean of `(ratio - elapsed) x planned` over the ratios
    /// seen at its pool above its elapsed share, or its planned remainder with fewer than [`FEW`].
    pub fn residual(&self, server: &Server, node: NodeId, now: f64) -> f64 {
        let (ServerState::Busy { .. }, Some((began, planned))) = (&server.state, self.busy[node]) else { return server.residual(now) };
        let elapsed = if planned > 0.0 { (now - began) / planned } else { 0.0 };
        let above: Vec<f64> = self.seen(node).filter(|&r| r > elapsed).collect();
        if above.len() < FEW {
            return (began + planned - now).max(0.0);
        }
        planned * above.iter().map(|r| r - elapsed).sum::<f64>() / above.len() as f64
    }

    /// The squared spread of realised over planned minutes at `node`'s pool: the mean of
    /// `(ratio - 1)^2`, 0 with fewer than [`FEW`] observations.
    pub fn spread(&self, node: NodeId) -> f64 {
        let seen: Vec<f64> = self.seen(node).collect();
        if seen.len() < FEW { 0.0 } else { seen.iter().map(|r| (r - 1.0).powi(2)).sum::<f64>() / seen.len() as f64 }
    }

    fn seen(&self, node: NodeId) -> impl Iterator<Item = f64> + '_ {
        self.pools[node].into_iter().flat_map(|p| self.ratios[p].iter().copied())
    }

    /// Where pool `pool`'s window of joins starts: its oldest join once full, else the opening.
    pub fn since(&self, pool: usize) -> f64 {
        window_start(&self.joined[pool], self.opened)
    }
}

/// The start of a window of joins: its oldest once it holds [`WINDOW`], else `opened`.
pub fn window_start(log: &VecDeque<Joined>, opened: f64) -> f64 {
    match log.front() {
        Some(oldest) if log.len() >= WINDOW => oldest.at,
        _ => opened,
    }
}

/// Keep the last `cap` of `log`.
fn push<T>(log: &mut VecDeque<T>, item: T, cap: usize) {
    log.push_back(item);
    if log.len() > cap {
        log.pop_front();
    }
}
