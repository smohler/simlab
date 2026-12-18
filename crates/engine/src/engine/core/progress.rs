//! Where one admitted experiment's plan stands, and what becomes ready when (ENGINE_PLAN 1.2
//! events b and d, 1.4, 3.1 Q8). Replaces the old walk's `compute_sync_time`.
//!
//! **Readiness.** A step is ready when every step in its `deps` is complete AND each of its
//! plates is free: retrieved, and done with its own part of every lower-index step that names
//! it. The second clause keeps a plate in at most one step at a time even when a file does not
//! chain two steps naming it; steps are in topological order, so a plate meets them in index
//! order (each plate keeps a cursor into its own list of steps). A step that names no plate is
//! complete from the start and never released.
//! A step's readiness is decided by the completion that satisfies its LAST condition, at that
//! completion's instant `t_r`.
//!
//! **Q8, a converging group.** Nothing is routed before `t_r`: no plate travels to an
//! instrument not yet chosen, and an incomplete group never holds a queue position. A Multi
//! group joins the chosen instrument at `t_r + max over its plates of transit(origin, X)`
//! ([`Ready::join_at`]); a Single step's plates are routed one by one, each joining at
//! `t_r + transit(origin, X)`. Every plate free before `t_r` waited `t_r - free_since` for its
//! siblings; that is its SYNC WAIT ([`Ready::sync_waits`]), recorded as waiting, not transit.
//!
//! **Ends.** A plate is finished when every step naming it is complete; it is then returned to
//! its own storage node, or disposed of when its plan says so (`trash_after`). Remaining work
//! is the plan's: it drops by the planned minutes (`paths::work::Progress`), and a disposed
//! plate's planned return leaves it at disposal, since that return is never served.

use super::entry::NodeId;
use crate::paths::plan::Plan;
use crate::paths::work::Progress;
use std::sync::Arc;

/// One plate of a released step: where it is, and since when it has been free.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arrived {
    pub plate: u16,
    pub origin: NodeId,
    pub free_since: f64,
}

/// A step released for routing at `at`, with its plates.
#[derive(Debug, Clone, PartialEq)]
pub struct Ready {
    pub step: u16,
    pub at: f64,
    pub plates: Vec<Arrived>,
    /// The step's declared release instant (`-inf`: none). A plate's wait before it is the
    /// protocol's, not a wait for its siblings ([`Ready::planned_waits`]).
    pub release: f64,
}

impl Ready {
    /// When the group reaches the instrument it is routed to: the release instant plus the
    /// longest of its plates' transits (Q8).
    pub fn join_at(&self, transit: impl Fn(NodeId) -> f64) -> f64 {
        self.at + self.plates.iter().map(|p| transit(p.origin)).fold(0.0, f64::max)
    }

    /// Each plate's wait for its siblings: the release instant less when it was free, or less
    /// the step's declared release when that came later.
    pub fn sync_waits(&self) -> Vec<(u16, f64)> {
        self.plates.iter().map(|p| (p.plate, self.at - p.free_since.max(self.release.min(self.at)))).collect()
    }

    /// Each plate's wait for the step's declared release: the protocol's own wait (issue #24).
    pub fn planned_waits(&self) -> Vec<(u16, f64)> {
        self.plates.iter().map(|p| (p.plate, (self.release.min(self.at) - p.free_since).max(0.0))).filter(|(_, w)| *w > 0.0).collect()
    }
}

/// What a completion makes due.
#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    Step(Ready),
    /// Plate `plate`, at `origin` since `at`, goes back to storage.
    Return { plate: u16, origin: NodeId, at: f64 },
    /// Plate `plate`, at `origin` since `at`, is disposed of.
    Trash { plate: u16, origin: NodeId, at: f64 },
    /// Step `step` is ready but not released before `until`, its declared release (`paths::window`):
    /// its plates wait in storage meanwhile (`window/release.rs`).
    Wait { step: u16, until: f64 },
}

/// One admitted experiment's progress through its plan.
#[derive(Debug, Clone)]
pub struct Track {
    pub plan: Arc<Plan>,
    pub work: Progress,
    released: Vec<bool>,
    ended: Vec<bool>,
    free_since: Vec<f64>,
    at: Vec<NodeId>,
    /// Each plate's steps in index order, and how many of them it has finished.
    route: Vec<Vec<u16>>,
    cursor: Vec<usize>,
    /// Each step's declared release instant (`-inf`: none), and whether its wait was announced.
    release: Vec<f64>,
    waiting: Vec<bool>,
}

impl Track {
    /// Nothing done; each plate sits at `homes[p]`, its storage node.
    pub fn new(plan: Arc<Plan>, homes: Vec<NodeId>) -> Self {
        assert_eq!(homes.len(), plan.plates.len(), "one storage node per plate");
        let (steps, plates) = (plan.steps.len(), plan.plates.len());
        let route = (0..plates as u16).map(|p| (0..steps as u16).filter(|&i| plan.steps[i as usize].plates.contains(&p)).collect()).collect();
        let (released, ended, free_since, cursor) = (vec![false; steps], vec![false; plates], vec![0.0; plates], vec![0; plates]);
        let (release, waiting) = (vec![f64::NEG_INFINITY; steps], vec![false; steps]);
        Self { work: Progress::new(&plan), plan, released, ended, free_since, at: homes, route, cursor, release, waiting }
    }

    /// The experiment was submitted at `submit`: each step's declared release becomes an instant.
    pub fn submitted(mut self, submit: f64) -> Self {
        self.release = self.plan.steps.iter().map(|s| s.window.release(submit).unwrap_or(f64::NEG_INFINITY)).collect();
        self
    }

    /// Where plate `plate` stands now.
    pub fn location(&self, plate: u16) -> NodeId {
        self.at[plate as usize]
    }

    /// Plate `plate` is back at `node` (its storage) at `t`, waiting for a release.
    pub fn stowed(&mut self, plate: u16, node: NodeId, t: f64) {
        (self.at[plate as usize], self.free_since[plate as usize]) = (node, t);
    }

    /// Plate `plate` is at `node` now (it went home to wait for a sibling, `carry/held.rs`).
    pub fn moved(&mut self, plate: u16, node: NodeId) {
        self.at[plate as usize] = node;
    }

    /// What is due at `t` with nothing new done: a step whose release has come.
    pub fn tick(&mut self, t: f64) -> Vec<Next> {
        self.due(t)
    }

    /// Plate `plate`'s storage node is `node`: where its slot is, given when it gets one (an
    /// oversized experiment's owed plates get theirs after admission).
    pub fn place(&mut self, plate: u16, node: NodeId) {
        self.at[plate as usize] = node;
    }

    /// Plate `plate` has finished at least one step: where it stands is an instrument that
    /// served it, not just its storage node (Q3 asks this).
    pub fn stepped(&self, plate: u16) -> bool {
        self.cursor[plate as usize] > 0
    }

    /// Every plate is back in storage or disposed of: the experiment is done.
    pub fn settled(&self) -> bool {
        self.work.returned.iter().all(|&r| r)
    }

    /// Plate `plate` came out of storage at `t` (it is still at its storage node).
    pub fn retrieved(&mut self, plate: u16, t: f64) -> Vec<Next> {
        self.work.retrieved[plate as usize] = true;
        self.free_since[plate as usize] = t;
        self.due(t)
    }

    /// Step `step` finished for `plate` (`None`: the whole Multi group) at `node`, at `t`.
    pub fn completed(&mut self, step: u16, plate: Option<u16>, node: NodeId, t: f64) -> Vec<Next> {
        let plates: Vec<u16> = plate.map_or_else(|| self.plan.steps[step as usize].plates.clone(), |p| vec![p]);
        self.work.complete(&self.plan, step as usize, plates.len() as u16);
        for p in plates.into_iter().map(usize::from) {
            (self.free_since[p], self.at[p]) = (t, node);
            self.cursor[p] += usize::from(self.route[p].get(self.cursor[p]) == Some(&step));
        }
        self.due(t)
    }

    /// Plate `plate` is back in storage.
    pub fn returned(&mut self, plate: u16) {
        self.work.returned[plate as usize] = true;
    }

    /// Every plate has ended (returned or disposed of).
    pub fn finished(&self) -> bool {
        self.ended.iter().all(|&e| e)
    }

    /// Everything that is now due and was not before: released steps, then plate ends.
    fn due(&mut self, t: f64) -> Vec<Next> {
        let steps: Vec<usize> = (0..self.plan.steps.len()).filter(|&i| !self.released[i] && self.ready(i)).collect();
        let mut out: Vec<Next> = steps.into_iter().filter_map(|i| self.release_or_wait(i, t)).collect();
        let ends: Vec<u16> = (0..self.plan.plates.len() as u16).filter(|&p| !self.ended[p as usize] && self.plate_done(p)).collect();
        out.extend(ends.into_iter().map(|p| self.end(p)));
        out
    }

    /// Released now, or a wait announced once for a release still to come.
    fn release_or_wait(&mut self, i: usize, t: f64) -> Option<Next> {
        if self.release[i] <= t {
            return Some(self.release(i, t));
        }
        let first = !std::mem::replace(&mut self.waiting[i], true);
        first.then(|| Next::Wait { step: i as u16, until: self.release[i] })
    }

    fn release(&mut self, i: usize, t: f64) -> Next {
        self.released[i] = true;
        let plates = self.plan.steps[i].plates.iter().map(|&p| self.arrived(p)).collect();
        Next::Step(Ready { step: i as u16, at: t, plates, release: self.release[i] })
    }

    /// The flag marks the plate ended; a disposed plate's return was never counted as work.
    fn end(&mut self, p: u16) -> Next {
        let (plate, origin, at) = (p, self.at[p as usize], self.free_since[p as usize]);
        self.ended[p as usize] = true;
        let trashed = self.plan.plates[p as usize].trash_after.is_some();
        self.work.returned[p as usize] |= trashed;
        if trashed { Next::Trash { plate, origin, at } } else { Next::Return { plate, origin, at } }
    }

    fn arrived(&self, p: u16) -> Arrived {
        Arrived { plate: p, origin: self.at[p as usize], free_since: self.free_since[p as usize] }
    }

    fn ready(&self, i: usize) -> bool {
        let s = &self.plan.steps[i];
        !s.plates.is_empty() && s.deps.iter().all(|&d| self.complete(d as usize)) && s.plates.iter().all(|&p| self.next_is(p, i))
    }

    /// Retrieved, and `step` is the next step of its own.
    fn next_is(&self, p: u16, step: usize) -> bool {
        let p = usize::from(p);
        self.work.retrieved[p] && self.route[p].get(self.cursor[p]).is_some_and(|&s| usize::from(s) == step)
    }

    /// Retrieved and done with every step that names it.
    fn plate_done(&self, p: u16) -> bool {
        let p = usize::from(p);
        self.work.retrieved[p] && self.cursor[p] == self.route[p].len()
    }

    fn complete(&self, step: usize) -> bool {
        self.work.done[step] as usize >= self.plan.steps[step].plates.len()
    }
}
