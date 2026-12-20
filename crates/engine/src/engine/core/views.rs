//! What a rule may READ (ENGINE_PLAN 2.2): the live view of each experiment ([`ExpView`]) and of
//! the lab ([`LabState`]). Engine-owned; a rule gets shared references only.
//!
//! Every number is physical or declared. `work_total`, `work_remaining` and `path_remaining`
//! come from the experiment's plan (`paths::work`, Q5); `served_minutes` is the real minutes
//! its entries have held instruments; the labels (priority, deadline, tickets, class, task)
//! are the event's own, `None` when it has none. There is no proxy.
//!
//! A [`Task`] is a recurring task: a `task` name (a file's, or a generated stream's) with its
//! `period`. A periodic event with no task name is its own task.

use super::entry::{Entry, ExpId, NodeId};
use super::servers::Servers;
use crate::demand::DemandEvent;
use crate::graph::{Graph, NodeTraits};
use crate::paths::plan::Plan;
use crate::parameters::Hours;
use crate::paths::work::{self, Progress};
use std::collections::HashMap;
use std::sync::Arc;

/// A recurring task: its id, its period T, and the job's relative deadline D when it has one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Task {
    pub id: usize,
    pub period: f64,
    pub relative_deadline: Option<f64>,
}

/// One experiment, live.
#[derive(Debug, Clone)]
pub struct ExpView {
    pub id: ExpId,
    pub submit: f64,
    pub plates: u16,
    pub priority: Option<u8>,
    pub deadline: Option<f64>,
    pub tickets: Option<u32>,
    pub class: Option<u8>,
    pub task: Option<Task>,
    pub work_total: f64,
    pub work_remaining: f64,
    pub path_remaining: f64,
    pub served_minutes: f64,
    pub plan: Arc<Plan>,
    /// What of the plan is done, as `work_remaining` was last measured on (the priced rules split it by pool).
    pub progress: Progress,
}

impl ExpView {
    /// `entry`'s step's OWN deadline (issue #40): its `due`, else its `expires`, counted from its
    /// anchor (its scheduled release, else when the entry joined this queue). `None` for a step
    /// that states neither, and for a storage visit.
    pub fn step_due(&self, entry: &Entry) -> Option<f64> {
        let w = &self.plan.steps.get(entry.step as usize).filter(|_| !entry.pinned())?.window;
        w.due.or(w.expires).map(|d| w.anchor(self.submit, entry.ready) + d)
    }

    /// `e` at arrival, nothing done, with its plan and task.
    pub fn new(e: &DemandEvent, plan: Arc<Plan>, task: Option<Task>, layout: &Layout) -> Self {
        let work_total = work::work_total(&plan);
        let progress = Progress::new(&plan);
        let path_remaining = work::path_remaining(&plan, &progress, &|a, b| layout.hop(a, b));
        let tickets = e.tickets.map(|t| u32::try_from(t).unwrap_or(u32::MAX));
        let (id, submit, plates) = (e.experiment_id, e.time, plan.plates.len() as u16);
        let (priority, deadline, class) = (e.priority, e.deadline, e.class);
        Self { id, submit, plates, priority, deadline, tickets, class, task, work_total, work_remaining: work_total, path_remaining, served_minutes: 0.0, plan, progress }
    }

    /// The remaining work after `progress`.
    pub fn refresh(&mut self, progress: &Progress, layout: &Layout) {
        self.work_remaining = work::work_remaining(&self.plan, progress);
        self.path_remaining = work::path_remaining(&self.plan, progress, &|a, b| layout.hop(a, b));
        self.progress.clone_from(progress);
    }
}

/// The run's experiments, by id.
#[derive(Debug, Clone, Default)]
pub struct Experiments {
    views: Vec<ExpView>,
    index: super::entry::Map<ExpId, usize>,
}

impl Experiments {
    pub fn new(views: Vec<ExpView>) -> Self {
        let index = views.iter().enumerate().map(|(i, v)| (v.id, i)).collect();
        Self { views, index }
    }

    /// Experiment `id`. Panics on an id the run does not hold.
    pub fn get(&self, id: ExpId) -> &ExpView {
        &self.views[self.slot(id)]
    }

    /// Experiment `id`'s plan.
    pub fn plan(&self, id: ExpId) -> Arc<Plan> {
        Arc::clone(&self.get(id).plan)
    }

    pub fn get_mut(&mut self, id: ExpId) -> &mut ExpView {
        let i = self.slot(id);
        &mut self.views[i]
    }

    /// Ids are usually the positions (a week is numbered in arrival order), so that is tried first.
    fn slot(&self, id: ExpId) -> usize {
        if self.views.get(id).is_some_and(|v| v.id == id) {
            return id;
        }
        *self.index.get(&id).unwrap_or_else(|| panic!("no experiment {id} in this run"))
    }
}

/// Each event's task: a named task keeps one id across its jobs; an unnamed periodic event is its
/// own task; an event without a period has none. A task's relative deadline D is ONE number
/// (DMS's static priority): the least `deadline - release` over the jobs that declare a
/// deadline, so a file whose jobs of one task differ is ranked on the task's tightest.
pub fn tasks(events: &[DemandEvent]) -> Vec<Option<Task>> {
    let mut named: HashMap<&str, usize> = HashMap::new();
    let (mut next, mut ids) = (0, Vec::with_capacity(events.len()));
    for e in events {
        let Some(period) = e.period else {
            ids.push(None);
            continue;
        };
        let id = e.task.as_deref().map_or(next, |n| *named.entry(n).or_insert(next));
        next += usize::from(id == next);
        ids.push(Some((id, period)));
    }
    let mut least: HashMap<usize, f64> = HashMap::new();
    for (e, t) in events.iter().zip(&ids) {
        if let (Some((id, _)), Some(d)) = (t, e.deadline) {
            least.entry(*id).and_modify(|l| *l = l.min(d - e.time)).or_insert(d - e.time);
        }
    }
    ids.into_iter().map(|t| t.map(|(id, period)| Task { id, period, relative_deadline: least.get(&id).copied() })).collect()
}

/// The facility's fixed shape, computed once per run: each class's instruments in node-id
/// order, each bench's instruments, the mean hop between every pair of classes, and every
/// node-to-node transit as a dense table (rebuild slice 5b: `Graph::edge_weight` hashes a pair
/// per call, and routing asks it once per candidate per plate origin, the run's inner loop).
#[derive(Debug, Clone)]
pub struct Layout {
    pub classes: HashMap<NodeTraits, Vec<NodeId>>,
    pub benches: Vec<Vec<NodeId>>,
    /// When instruments can be loaded (`Parameters::hours`); round the clock unless the run says.
    pub hours: Hours,
    costs: Costs,
}

/// The two tables of what moving costs, kept as one type so [`Layout`] stays cohesive: the mean
/// hop between every pair of classes and every node-to-node transit.
#[derive(Debug, Clone)]
struct Costs {
    hops: [[f64; CLASSES]; CLASSES],
    transit: Vec<f64>,
    nodes: usize,
}

impl Costs {
    fn new(graph: &Graph, classes: &HashMap<NodeTraits, Vec<NodeId>>) -> Self {
        let mut hops = [[0.0; CLASSES]; CLASSES];
        for (&a, &b) in classes.keys().flat_map(|a| classes.keys().map(move |b| (a, b))) {
            hops[class_index(a)][class_index(b)] = work::mean_hop(graph, a, b);
        }
        let nodes = graph.nodes.len();
        let transit = (0..nodes * nodes).map(|i| graph.edge_weight(i / nodes, i % nodes)).collect();
        Self { hops, transit, nodes }
    }

    fn transit(&self, from: NodeId, to: NodeId) -> f64 {
        self.transit[from * self.nodes + to]
    }

    fn hop(&self, a: NodeTraits, b: NodeTraits) -> f64 {
        self.hops[class_index(a)][class_index(b)]
    }
}

impl Layout {
    pub fn new(graph: &Graph) -> Self {
        let mut classes: HashMap<NodeTraits, Vec<NodeId>> = HashMap::new();
        let mut benches: Vec<Vec<NodeId>> = Vec::new();
        for n in &graph.nodes {
            classes.entry(n.traits).or_default().push(n.id);
            benches.resize_with(benches.len().max(n.bench + 1), Vec::new);
            benches[n.bench].push(n.id);
        }
        let costs = Costs::new(graph, &classes);
        Self { classes, benches, hours: Hours::default(), costs }
    }

    /// The transit from node `from` to node `to`: `Graph::edge_weight`, read from the table.
    pub fn transit(&self, from: NodeId, to: NodeId) -> f64 {
        self.costs.transit(from, to)
    }

    /// The instruments of `class`, in node-id order; empty when the lab has none.
    pub fn class(&self, class: NodeTraits) -> &[NodeId] {
        self.classes.get(&class).map_or(&[], Vec::as_slice)
    }

    /// The mean transit from an instrument of `a` to one of `b`; 0 when either is absent.
    pub fn hop(&self, a: NodeTraits, b: NodeTraits) -> f64 {
        self.costs.hop(a, b)
    }
}

/// How many instrument classes there are: capacity (Single, Multi, Trash, Storage) x duration.
const CLASSES: usize = 8;

/// A class's row in the hop table.
fn class_index(t: NodeTraits) -> usize {
    use crate::graph::{NodeCapacity, NodeDuration};
    let c = match t.capacity { NodeCapacity::SingleSample => 0, NodeCapacity::MultiSample => 1, NodeCapacity::Trash => 2, NodeCapacity::Storage => 3 };
    2 * c + usize::from(t.duration == NodeDuration::LongDuration)
}

/// The lab as a rule sees it: the graph, every server (read-only), the fixed layout, and every
/// carrier unit now (empty on a lab without `[[carrier]]`).
#[derive(Debug, Clone, Copy)]
pub struct LabState<'a> {
    pub graph: &'a Graph,
    pub servers: &'a Servers,
    pub layout: &'a Layout,
    pub carriers: &'a [crate::scheduler::CarrierView],
}

impl LabState<'_> {
    /// The instruments of `node`'s bench (itself included) that may serve a step of its class
    /// naming the type `wanted`: the ones that step can compete for there. A bench's storage
    /// robot, its other classes and its other types are not peers, so their traffic is not load.
    pub fn peers<'b>(&'b self, node: NodeId, wanted: Option<&'b str>) -> impl Iterator<Item = NodeId> + 'b {
        let (bench, class) = (self.graph.nodes[node].bench, self.graph.nodes[node].traits);
        let serves = move |n: &NodeId| self.graph.nodes[*n].traits == class && self.graph.nodes[*n].serves(wanted);
        self.layout.benches[bench].iter().copied().filter(serves)
    }

    /// Minutes of work not yet done at `node`'s peers for `wanted` at `now` (in service, under
    /// repair, queued and travelling there), and how many peers there are.
    pub fn peer_load(&self, node: NodeId, wanted: Option<&str>, now: f64) -> (f64, usize) {
        self.peers(node, wanted).fold((0.0, 0), |(m, k), n| (m + self.servers.list[n].residual(now) + self.servers.list[n].pending_minutes(), k + 1))
    }
}
