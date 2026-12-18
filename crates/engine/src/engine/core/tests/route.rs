//! The shared routers, on candidates built by `Server::candidate` from live servers of ONE
//! class, in node-id order, as the routing step lists them.

use super::{experiments, job};
use crate::engine::core::{EntryIds, LabState, Layout, NodeId, Servers};
use crate::graph::Graph;
use crate::parameters::Parameters;
use crate::scheduler::{compose, Candidate, RouteCtx};
use crate::scheduler::rng::sched_rng;
use crate::engine::core::Visit;

const NOW: f64 = 100.0;

/// The default facility and the instruments of its largest class, in node-id order.
fn facility() -> (Graph, Vec<NodeId>) {
    let graph = Graph::build(&Parameters::default());
    let layout = Layout::new(&graph);
    let class = layout.classes.values().max_by_key(|ns| (ns.len(), ns[0])).cloned().unwrap_or_default();
    assert!(class.len() >= 3, "the default lab has a class of three or more");
    (graph, class)
}

/// Each `(transit, minutes)` on the class's first instruments.
fn candidates(graph: &Graph, servers: &Servers, class: &[NodeId], legs: &[(f64, f64)]) -> Vec<Candidate> {
    let at = |n: NodeId| (n, graph.nodes[n].bench);
    class.iter().zip(legs).map(|(&n, &(t, m))| servers.list[n].candidate(at(n), t, m, NOW)).collect()
}

/// What `router` answers for a one-plate step over `cands`.
fn route(graph: &Graph, servers: &Servers, cands: &[Candidate], router: impl FnOnce(&RouteCtx) -> NodeId) -> NodeId {
    let layout = Layout::new(graph);
    let exps = experiments(&[0.0], &[5.0], &layout);
    let lab = LabState { graph, servers, layout: &layout, carriers: &[] };
    let (exp, origin) = (exps.get(0), cands[0].node);
    let ctx = RouteCtx { now: NOW, exp, step: 0, visit: Visit::Process, plate: None, plates: 1, origin, time_sensitive: false, next_class: None, candidates: cands, lab: &lab, exps: &exps };
    router(&ctx)
}

/// Node `n` busy until `until` with a `plates`-plate entry, and `queued` 10-minute entries behind it.
fn load(servers: &mut Servers, ids: &mut EntryIds, n: NodeId, until: f64, plates: u16, queued: usize) {
    let mut e = job(9).enter(ids.issue(), NOW, until - NOW);
    e.plates = plates;
    servers.list[n].start(e, until);
    (0..queued).for_each(|_| servers.list[n].join(job(9).enter(ids.issue(), NOW, 10.0)));
}

/// A far idle instrument against a near one finishing a 3-minute service: earliest start takes
/// the near one (transit counts), least work the idle one (transit does not).
#[test]
fn earliest_start_counts_transit_and_least_work_ignores_it() {
    let (graph, class) = facility();
    let (mut servers, mut ids) = (Servers::new(graph.nodes.len()), EntryIds::default());
    load(&mut servers, &mut ids, class[1], NOW + 3.0, 1, 0);
    let cands = candidates(&graph, &servers, &class, &[(10.0, 5.0), (2.0, 5.0)]);
    assert_eq!((cands[0].start_est, cands[1].start_est), (NOW + 10.0, NOW + 3.0));
    assert_eq!(route(&graph, &servers, &cands, compose::earliest_start), class[1]);
    assert_eq!(route(&graph, &servers, &cands, compose::least_work), class[0]);
}

/// The sooner start loses to the sooner FINISH once this instrument's own minutes count.
#[test]
fn eft_adds_this_instruments_own_minutes() {
    let (graph, class) = facility();
    let servers = Servers::new(graph.nodes.len());
    let cands = candidates(&graph, &servers, &class, &[(5.0, 20.0), (10.0, 5.0)]);
    assert_eq!(route(&graph, &servers, &cands, compose::earliest_start), class[0]);
    assert_eq!(route(&graph, &servers, &cands, compose::eft), class[1]);
}

/// One 4-plate Multi group in service is more plates than two queued single-plate entries,
/// though it is less work.
#[test]
fn fewest_jobs_counts_each_plate_of_a_group() {
    let (graph, class) = facility();
    let (mut servers, mut ids) = (Servers::new(graph.nodes.len()), EntryIds::default());
    load(&mut servers, &mut ids, class[0], NOW + 1.0, 4, 0);
    load(&mut servers, &mut ids, class[1], NOW, 1, 1);
    let cands = candidates(&graph, &servers, &class[..2], &[(0.0, 5.0), (0.0, 5.0)]);
    assert_eq!((cands[0].plates, cands[1].plates), (4, 2));
    assert_eq!(route(&graph, &servers, &cands, compose::fewest_jobs), class[1]);
    assert_eq!(route(&graph, &servers, &cands, compose::least_work), class[0]);
}

/// Identical candidates: every deterministic router takes the lowest node id.
#[test]
fn ties_go_to_the_lowest_node_id() {
    let (graph, class) = facility();
    let servers = Servers::new(graph.nodes.len());
    let cands = candidates(&graph, &servers, &class, &[(4.0, 5.0); 3]);
    let routers: [fn(&RouteCtx) -> NodeId; 4] = [compose::earliest_start, compose::eft, compose::least_work, compose::fewest_jobs];
    assert!(routers.iter().all(|r| route(&graph, &servers, &cands, r) == class[0]));
}

/// The uniform router reaches every candidate and replays on the same stream.
#[test]
fn uniform_reaches_every_candidate_and_follows_its_stream() {
    let (graph, class) = facility();
    let servers = Servers::new(graph.nodes.len());
    let cands = candidates(&graph, &servers, &class, &[(4.0, 5.0); 3]);
    let draws = |seed| {
        let mut rng = sched_rng(seed);
        (0..60).map(|_| route(&graph, &servers, &cands, |c| compose::uniform(c, &mut rng))).collect::<Vec<_>>()
    };
    assert!(class[..3].iter().all(|n| draws(1).contains(n)));
    assert_eq!(draws(1), draws(1));
}
