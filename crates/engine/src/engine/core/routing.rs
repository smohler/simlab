//! ROUTING (rebuild slice 5a2, ENGINE_PLAN 1.2 event b, Q1): when a step becomes ready, the
//! rule's `Session::route` picks the instrument, among the candidates listed here, and the plate
//! (or its group) travels there and JOINS that instrument's queue after its transit. Nothing is
//! booked: the instrument's discipline decides later, in simulated time, when to serve it.
//!
//! **Candidates** are the UP instruments that may serve the step (its class, and its type if it
//! names one, `Node::serves`; below, "class" means these), in node-id order, each as it
//! stands now (`Server::candidate`: transit from the plate's origin, this step's minutes on that
//! instrument, the rest of its service, the minutes queued there). A group's transit to a
//! candidate is its plates' LONGEST leg (Q8). When every instrument of the class is down, all
//! are offered, each starting after its repair (`start_est` counts the rest of the repair). The
//! rule's answer must be a candidate; anything else is a bug and panics.
//!
//! **A join at a node that is down** routes the job again, from that node (it is physically
//! there), but ONLY while some instrument of its class is up. When none is, the job joins that
//! node's queue and waits there: it is never carried between down instruments, and a
//! one-instrument class never routes a job back to itself at the same instant. The FIRST repair
//! in its class offers it to the rule again (`failure.rs` `repaired`), so it waits for that one,
//! not for the repair of the instrument it happened to be sent to. Retrieve, Park and
//! Return are never routed (`Visit::pinned`): they happen at the plate's own storage node and
//! wait out a repair in its queue.
//!
//! **Under a timetable** (`Session::timetable`) every instrument that may serve the step is a
//! candidate, down or up, and a join at a down one waits there for its repair: the plan, not the
//! moment, says where work goes. A timetable that `replans` has a join at a down one routed again
//! while another instrument that may serve it is up (it is how the work a failure moved reaches
//! its new plan, `failure.rs`); routed back to the down one it stands at, it waits there for the
//! repair (a plan may wait for one), since sent there it would arrive again at the same instant,
//! at no transit, and be routed again, forever.

use super::entry::{EntryId, ExpId, Job, NodeId, Visit};
use super::events::Kind;
use super::state::Core;
use super::views::LabState;
use crate::graph::NodeTraits;
use crate::scheduler::{Candidate, RouteCtx};

impl Core<'_> {
    /// Route `job`, whose plates stand at `origins`, and send it on its way.
    pub(super) fn route_and_travel(&mut self, job: Job, origins: &[NodeId]) {
        let node = self.route(job, origins);
        self.travel(job, origins, node);
    }

    /// The instrument the rule picks for `job` from `origins`; the rule hears its routing
    /// committed (`Session::on_route`), as the caller sends the job there.
    pub(super) fn route(&mut self, job: Job, origins: &[NodeId]) -> NodeId {
        let nodes = self.offered(job);
        let mut from = origins.to_vec();
        from.sort_unstable();
        from.dedup();
        let leg = |n: NodeId| from.iter().map(|&o| self.layout.transit(o, n)).fold(0.0, f64::max);
        let cands = self.candidates(job.exp, &nodes, leg, |n| self.minutes_for(job, n));
        let node = self.ask(job, origins[0], &cands);
        self.session.on_route(&job, node, self.now);
        node
    }

    /// Ask the rule, among `cands`, for `job` whose plates stand at `origin`.
    pub(super) fn ask(&mut self, job: Job, origin: NodeId, cands: &[Candidate]) -> NodeId {
        let next_class = self.next_class(job);
        let carriers = self.carrier_views();
        let lab = LabState { graph: self.graph, servers: &self.servers, layout: &self.layout, carriers: &carriers };
        let exp = self.exps.get(job.exp);
        let (step, visit, plates, time_sensitive) = (job.step, job.visit, job.plates, job.time_sensitive);
        let ctx = RouteCtx { now: self.now, exp, step, visit, plate: job.plate, plates, origin, time_sensitive, next_class, candidates: cands, lab: &lab, exps: &self.exps };
        let node = self.session.route(&ctx, &mut self.rng);
        assert!(cands.iter().any(|c| c.node == node), "experiment {}: the rule routed to node {node}, which is not a candidate", job.exp);
        node
    }

    /// `nodes` as candidates for a step of `exp`, reached after `leg(node)` and taking `minutes(node)`
    /// there, starting in the hours it may start in there (`start_hours`).
    pub(super) fn candidates(&self, exp: ExpId, nodes: &[NodeId], leg: impl Fn(NodeId) -> f64, minutes: impl Fn(NodeId) -> f64) -> Vec<Candidate> {
        let at = |n: NodeId| (n, self.graph.nodes[n].bench);
        nodes.iter().map(|&n| self.servers.list[n].candidate(at(n), leg(n), minutes(n), self.now).within(&self.start_hours(n, exp), self.now)).collect()
    }

    /// May `node` serve `job`: its class, and its type if the step names one (`Node::serves`).
    pub(super) fn serves(&self, node: NodeId, job: Job) -> bool {
        let step = &self.exps.get(job.exp).plan.steps[job.step as usize];
        let n = &self.graph.nodes[node];
        n.traits == step.class && n.serves(step.instrument_type.as_deref()) && self.in_zone(job.exp, node)
    }

    /// A job that reaches a down instrument goes on elsewhere, when some instrument that may serve
    /// it is up, unless a timetable that is not revised keeps it there.
    fn moves_on(&self, job: Job) -> bool {
        !self.keeps_work() && self.any_up(job)
    }

    /// Is some instrument that may serve `job` up?
    fn any_up(&self, job: Job) -> bool {
        self.layout.class(self.class_of(job)).iter().any(|&n| self.serves(n, job) && !self.servers.list[n].is_down())
    }

    /// The up instruments that may serve `job`, or every one that may when none is up or the
    /// rule keeps a timetable. A step nobody may serve is refused before a run (`protocol::scenario`).
    fn offered(&self, job: Job) -> Vec<NodeId> {
        let step = &self.exps.get(job.exp).plan.steps[job.step as usize];
        let wanted = step.instrument_type.as_deref();
        let may = self.layout.class(step.class).iter().copied().filter(|&n| (wanted.is_none() || self.graph.nodes[n].serves(wanted)) && self.in_zone(job.exp, n));
        let up: Vec<NodeId> = may.clone().filter(|&n| !self.servers.list[n].is_down()).collect();
        let offered = if up.is_empty() || self.session.timetable() { may.collect() } else { up };
        assert!(!offered.is_empty(), "experiment {}: the lab has no instrument for step {}", job.exp, job.step);
        offered
    }

    /// The job leaves `origins` now and joins `node` after its longest leg.
    pub(super) fn travel(&mut self, job: Job, origins: &[NodeId], node: NodeId) {
        let leg = |o: &NodeId| self.layout.transit(*o, node);
        let from = *origins.iter().max_by(|a, b| leg(a).total_cmp(&leg(b))).expect("a job travels from somewhere");
        let minutes = self.minutes_for(job, node);
        self.send(self.now + leg(&from), Job { from, ..job }, node, minutes);
    }

    /// `job` is on its way to `node`, which it joins at `t`, taking `minutes` there. Until then it
    /// counts as INBOUND at `node` (`Server::expect`), so a router deciding meanwhile sees the work
    /// already sent there: a burst of plates released at one instant does not all pick the same
    /// idle instrument because none of them has arrived yet.
    /// With carriers (`carry`), a job that changes place waits for one instead.
    pub(super) fn send(&mut self, t: f64, job: Job, node: NodeId, minutes: f64) {
        if self.carry.on && job.from != node {
            let pickups = self.plates_of_job(job).into_iter().map(|p| (job.from, p)).collect();
            return self.request_move(job, node, (minutes, t - self.now), pickups);
        }
        if self.carry.on && !self.can_take_now(node) {
            // Already at `node`, which can neither start it now nor keep it waiting: it parks.
            return self.park_job(job, node);
        }
        self.servers.list[node].expect(minutes, job.plates);
        self.events.push(t, Kind::Join { job, node, minutes });
    }

    /// A [`Kind::Join`]: the job reached `node`. The entry it became, if it joined the queue there.
    pub(super) fn arrive_at(&mut self, job: Job, node: NodeId, minutes: f64) -> Option<EntryId> {
        self.servers.list[node].arrived(minutes, job.plates);
        if self.expired_on_arrival(job, node) {
            return None;
        }
        if self.servers.list[node].is_down() && !job.visit.pinned() && self.moves_on(job) {
            let job = Job { from: node, ..job };
            let to = self.route(job, &[node]);
            // Routed back to where it stands, it waits there for the repair: sent, it would
            // arrive again at this instant at no transit, and be routed again, forever.
            if to != node {
                self.travel(job, &[node], to);
                return None;
            }
        }
        Some(self.enter(job, node, minutes))
    }

    /// `job` joins `node`'s queue now, taking `minutes` there.
    pub(super) fn enter(&mut self, job: Job, node: NodeId, minutes: f64) -> EntryId {
        let entry = job.enter(self.ids.issue(), self.now, minutes);
        self.servers.list[node].join(entry);
        self.servers.touch(node);
        self.session.on_enqueue(&entry, node, self.exps.get(job.exp));
        entry.id
    }

    /// `job`'s minutes on `node`: the plan step's minutes there, or its plate's storage minutes.
    /// A park holds the storage robot for the plate's planned return minutes (stated).
    pub(super) fn minutes_for(&self, job: Job, node: NodeId) -> f64 {
        let plan = &self.exps.get(job.exp).plan;
        let plate = || &plan.plates[job.plate.expect("a storage visit carries one plate") as usize];
        match job.visit {
            Visit::Process | Visit::Measure => plan.minutes_on(job.step as usize, node, self.graph, self.params),
            Visit::Retrieve => plate().retrieve_min,
            Visit::Park | Visit::Return => plate().return_min,
        }
    }

    /// The class `job` needs: its plan step's.
    fn class_of(&self, job: Job) -> NodeTraits {
        self.exps.get(job.exp).plan.steps[job.step as usize].class
    }

    /// The class of the first later step that depends on this one, if any.
    fn next_class(&self, job: Job) -> Option<NodeTraits> {
        let plan = &self.exps.get(job.exp).plan;
        plan.first_successor(job.step as usize).map(|j| plan.steps[j].class)
    }
}
