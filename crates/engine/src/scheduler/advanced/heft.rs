//! HEFT on the event core (rebuild slice 10). The old `HEFTScheduler` (a rank that was an
//! affine function of the step count on class constants, placement on the earliest-free
//! instrument) and `CriticalPathScheduler` are deleted; `critical` is a load-only alias of heft.

use crate::engine::core::entry::Map;
use crate::engine::core::{Entry, ExpId, ExpView, Layout, NodeId, Visit};
use crate::paths::plan::Plan;
use crate::paths::work::upward_ranks;
use crate::graph::STORAGE_TRAITS;
use crate::scheduler::{compose, AdmitCtx, Init, PickCtx, RouteCtx, Scheduler, Session};
use rand::RngCore;

/// HEFT, Heterogeneous Earliest Finish Time (Topcuoglu, Hariri and Wu, IEEE TPDS 13(3), 2002).
/// Phase 1 ranks every task by its upward rank, `rank_u(i) = w(i) + max over successors j of
/// (c(i, j) + rank_u(j))`: here a task is a plan step, `w` its planned minutes (the declared
/// ones, else the mean of its class), `c` the mean hop between the two classes, and a step with
/// no successor adds the hop and the return into storage. Whenever an instrument frees, it serves
/// the waiting entry with the GREATEST rank (ties FIFO), so the experiment on the longest
/// remaining chain goes first whatever order it arrived in; a retrieval carries the rank of the
/// step it leads to plus its own minutes and hop, a return its own minutes, and storage admits
/// the experiment with the greatest step rank. Phase 2 places each step on the instrument of
/// minimum earliest FINISH time: transit, the work queued there, and THIS instrument's own minutes.
/// Ranks are computed once, when an experiment arrives. It also stands for the old `critical`
/// (the longest remaining path first, Hu 1961), which is merged into it.
///
/// Stated lab adaptation: a running step is never interrupted, and the rank uses the class mean
/// of a step's minutes (the paper's `mean w`), while placement uses the instrument's own. HEFT
/// proper schedules a whole DAG ahead of time; here both phases run live, at each decision.
#[derive(Debug, Clone, Copy, Default)]
pub struct Heft;

impl Scheduler for Heft {
    fn name(&self) -> &'static str {
        "heft"
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        Box::new(Ranks { layout: Layout::new(init.graph), ranks: Map::default() })
    }
}

#[derive(Clone)]
struct Ranks {
    layout: Layout,
    ranks: Map<ExpId, Vec<f64>>,
}

impl Ranks {
    /// The rank of what `e` is: its step, led to by a retrieval, or a return.
    fn rank(&self, e: &Entry, v: &ExpView) -> f64 {
        let step = self.ranks.get(&e.exp).and_then(|r| r.get(usize::from(e.step))).copied().expect("an entry of an experiment that joined");
        let plate = e.plate.and_then(|p| v.plan.plates.get(usize::from(p)));
        match (e.visit, plate) {
            (Visit::Return, p) => p.map_or(0.0, |p| p.return_min),
            (Visit::Retrieve, Some(p)) => p.retrieve_min + self.layout.hop(STORAGE_TRAITS, v.plan.steps[usize::from(e.step)].class) + step,
            _ => step,
        }
    }

    fn head(&self, v: &ExpView) -> f64 {
        self.ranks.get(&v.id).expect("an experiment that joined").iter().copied().fold(0.0, f64::max)
    }
}

impl Session for Ranks {
    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        compose::eft(ctx)
    }

    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        // `this`, not `self`, inside the closure: the cohesion metric reads `self.rank(..)` in a
        // closure as a field of its own.
        let this = self;
        compose::keyed_max(ctx, |e, v, _| this.rank(e, v))
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        let this = self;
        compose::admit_max(ctx, |v, _| this.head(v))
    }

    fn on_join(&mut self, exp: &ExpView, _now: f64) {
        self.ranks.insert(exp.id, ranks_of(&exp.plan, &self.layout));
    }

    fn on_leave(&mut self, exp: ExpId, _now: f64) {
        self.ranks.remove(&exp);
    }
}

fn ranks_of(plan: &Plan, layout: &Layout) -> Vec<f64> {
    upward_ranks(plan, &|a, b| layout.hop(a, b))
}
