//! CARRIERS (`[[carrier]]`, `lab_manifest::carry`, `graph::CarrierPool`): transport as a resource.
//!
//! A lab that states no carrier runs none of this: a move takes its transit and nothing else.
//! With carriers, every move between two nodes (`Core::send`; `carry_off` for a released group
//! whose plates stand in several places) is a REQUEST that waits for a unit of a kind that serves
//! every bench it touches and is on shift. When units are free, the oldest request a free unit
//! can take goes first, to the free unit nearest its pickup (the lower index on a tie): the order
//! the engine keeps until a rule may choose. The unit travels empty to the pickup, then loaded to
//! the destination (`Kind::Deliver`), each leg at the lab's transit time; one trip carries one
//! load, a plate or the plates of one multi-plate step (a group picked up in several places is
//! fetched from the farthest, as its transit always was). When two or more waiting moves are
//! takeable, the rule chooses which goes first (`Session::carry`, `order.rs`; the oldest by
//! default, the order above). A unit off shift finishes its trip and
//! takes nothing new until its shift opens (`Kind::Carriers`). A move no kind can make, between
//! benches no one carrier serves, is a lab the manifest check refuses; met at run time it stops
//! the run, naming the move, rather than leave the plate waiting for ever (`request_move`).
//! Disposal is not a move: a plate goes into the chute where it stands, as before.
//!
//! `door.rs`: what happens at the destination (holding at a full door), and the late
//! deliveries; `held.rs`: a finished plate waits inside its instrument for its carrier
//! (blocking), and a plate waiting for a sibling goes home (stowing); `swap.rs`: a unit holding
//! at a blocked door swaps with the finished plate, and the stack invariant; `order.rs`: the
//! rule's carrier order, and the units as a rule sees them; `hotel.rs`: a plate hotel beside an
//! instrument, whose own arm takes the finished plate out.

mod door;
mod held;
mod hotel;
mod order;
mod swap;

use super::entry::{EntryId, ExpId, Job, Map, NodeId};
use super::events::Kind;
use super::progress::{Arrived, Ready};
use super::state::Core;
use crate::engine::{CarrierUse, Carriers};
use crate::graph::{CarrierPool, Graph};
use crate::scheduler::MoveView;
use order::view;

/// One unit: its kind (an index into the lab's carriers), where it stands, since when it is busy
/// (`None`: free), and while busy the move it carries and, until delivered, when its trip ends.
#[derive(Debug, Clone)]
struct Unit {
    pool: usize,
    at: NodeId,
    busy: Option<f64>,
    load: Option<MoveView>,
    arrives: Option<f64>,
}

/// A move waiting for a carrier: the job (its `from` is the pickup), where it goes and takes how
/// long there, the loaded leg, every plate it picks up and where, and when it was asked for.
#[derive(Debug, Clone)]
struct Move {
    job: Job,
    node: NodeId,
    minutes: f64,
    loaded: f64,
    pickups: Vec<(NodeId, u16)>,
    asked: f64,
}

/// The carriers' state, and what the run reports of them.
#[derive(Clone, Debug, Default)]
pub(super) struct Carry {
    pub on: bool,
    pools: Vec<CarrierPool>,
    units: Vec<Unit>,
    pending: Vec<Move>,
    /// The `Kind::Carriers` wake-up already in the heap.
    waking: f64,
    tally: Vec<CarrierUse>,
    /// When each instrument last became free to start a plate, for late deliveries.
    idle_since: Map<NodeId, f64>,
    late: (usize, f64),
    /// Entries in an instrument's queue held at its door by a unit (no room): entry, unit, since.
    door: Map<NodeId, Vec<(EntryId, usize, f64)>>,
    /// Entries handed INTO an idle instrument with no stack place: it starts them next.
    loaded: Map<NodeId, Vec<EntryId>>,
    /// Finished plates inside each instrument, waiting for a carrier (`held.rs`), and since when
    /// the instrument has held any.
    inside: Map<NodeId, Vec<(ExpId, u16)>>,
    held_since: Map<NodeId, f64>,
    blocked_minutes: f64,
    /// Plates leaving an instrument (by a move, the chute or a step in place) in this completion.
    leaving: Vec<(NodeId, ExpId, u16)>,
    /// Plates on their way home to wait for a sibling, and released steps waiting for them.
    stowing: Map<(ExpId, u16), ()>,
    deferred: Vec<(ExpId, Ready)>,
    /// The instruments that state a `stack`, whose invariant `swap.rs` asserts.
    stacked: Vec<NodeId>,
    /// The plate hotels (`hotel.rs`).
    hotels: hotel::Hotels,
}

impl Carry {
    /// The lab's carriers, every unit free and standing at the first node its kind serves.
    pub fn of(graph: &Graph) -> Self {
        let pools: Vec<CarrierPool> = graph.lab.as_ref().map(|l| l.carriers.clone()).unwrap_or_default();
        let start = |p: &CarrierPool| graph.nodes.iter().find(|n| p.serves(n.bench)).map_or(0, |n| n.id);
        let units = pools.iter().enumerate().flat_map(|(pool, p)| (0..p.count).map(move |_| Unit { pool, at: start(p), busy: None, load: None, arrives: None })).collect();
        let tally = pools.iter().map(|p| CarrierUse { name: p.name.clone(), kind: p.kind.name().to_string(), count: p.count, ..CarrierUse::default() }).collect();
        let stacked = graph.nodes.iter().filter(|n| n.ops.stack.is_some()).map(|n| n.id).collect();
        Self { on: !pools.is_empty(), pools, units, tally, stacked, hotels: hotel::Hotels::of(graph), waking: f64::NEG_INFINITY, ..Self::default() }
    }
}

impl Core<'_> {
    /// `job` leaves for `node`, `loaded` minutes away, taking `minutes` there: it waits for a
    /// carrier, and counts as inbound at `node` meanwhile.
    pub(super) fn request_move(&mut self, job: Job, node: NodeId, (minutes, loaded): (f64, f64), pickups: Vec<(NodeId, u16)>) {
        pickups.iter().for_each(|&(at, p)| self.carry.leaving.push((at, job.exp, p)));
        let mv = Move { job, node, minutes, loaded, pickups, asked: self.now };
        if !self.carry.pools.iter().any(|p| self.benches(&mv).iter().all(|&b| p.serves(b))) {
            let name = |n: NodeId| self.graph.nodes[n].name.clone().unwrap_or_else(|| format!("node {n}"));
            panic!("experiment {}: no [[carrier]] serves every bench of a move from {} to {}, so its plate can never move", job.exp, name(job.from), name(node));
        }
        self.servers.list[node].expect(minutes, job.plates);
        self.carry.pending.push(mv);
        self.assign_carriers();
    }

    /// A carrier's event: a delivery, or a shift opening with moves waiting.
    pub(super) fn carry_event(&mut self, kind: Kind) {
        match kind {
            Kind::Deliver { job, node, minutes, unit, asked } => self.deliver(job, node, (minutes, asked), unit),
            Kind::Carriers => self.assign_carriers(),
            Kind::Pickup { node, exp, plate } => self.unhold(node, exp, plate),
            Kind::Shelved(node) => self.shelved_now(node),
            _ => unreachable!("not a carrier's event: {kind:?}"),
        }
    }

    /// The built benches `mv` touches: its pickups' and its destination's.
    fn benches(&self, mv: &Move) -> Vec<usize> {
        mv.pickups.iter().map(|p| p.0).chain([mv.node]).map(|n| self.graph.nodes[n].bench).collect()
    }

    /// Free units on shift take the moves waiting, in the rule's order (`order.rs`), each the
    /// nearest unit that can; then a move no free unit can take may be made by a unit holding at a
    /// door, swapping.
    fn assign_carriers(&mut self) {
        while let Some(i) = self.next_move() {
            let u = self.free_unit(&self.carry.pending[i]).expect("a free unit can take the move");
            let mv = self.carry.pending.remove(i);
            self.start_trip(u, mv);
        }
        self.swap_at_doors();
        self.wake_carriers();
    }

    /// The free unit on shift nearest `mv`'s pickup whose kind serves every bench it touches.
    fn free_unit(&self, mv: &Move) -> Option<usize> {
        let benches = self.benches(mv);
        let fits = |u: &Unit| u.busy.is_none() && self.on_shift(u.pool) && benches.iter().all(|&b| self.carry.pools[u.pool].serves(b));
        let leg = |u: &Unit| self.layout.transit(u.at, mv.job.from);
        let free = self.carry.units.iter().enumerate().filter(|(_, u)| fits(u));
        free.min_by(|a, b| leg(a.1).total_cmp(&leg(b.1)).then(a.0.cmp(&b.0))).map(|(i, _)| i)
    }

    fn on_shift(&self, pool: usize) -> bool {
        self.carry.pools[pool].hours.is_none_or(|h| h.is_open(self.now))
    }

    /// Unit `u` takes `mv`: empty to the pickup, loaded to the destination.
    fn start_trip(&mut self, u: usize, mv: Move) {
        let empty = self.layout.transit(self.carry.units[u].at, mv.job.from);
        let unit = &mut self.carry.units[u];
        (unit.busy, unit.load, unit.arrives) = (Some(self.now), Some(view(&mv)), Some(self.now + empty + mv.loaded));
        let t = &mut self.carry.tally[self.carry.units[u].pool];
        (t.moves, t.waited_minutes) = (t.moves + 1, t.waited_minutes + self.now - mv.asked);
        let waits = |&(at, plate): &(NodeId, u16)| self.awaits_pickup(at, mv.job.exp, plate);
        let taken: Vec<Kind> = mv.pickups.iter().filter(|p| waits(p)).map(|&(node, plate)| Kind::Pickup { node, exp: mv.job.exp, plate }).collect();
        taken.into_iter().for_each(|k| self.events.push(self.now + empty, k));
        let (job, node, minutes, asked) = (mv.job, mv.node, mv.minutes, mv.asked);
        self.events.push(self.now + empty + mv.loaded, Kind::Deliver { job, node, minutes, unit: u, asked });
    }

    /// Unit `u` is free where it stands; the moves waiting may take it.
    fn release_unit(&mut self, u: usize) {
        let unit = &mut self.carry.units[u];
        let since = unit.busy.take().expect("a busy unit");
        (unit.load, unit.arrives) = (None, None);
        self.carry.tally[unit.pool].busy_minutes += self.now - since;
        self.assign_carriers();
    }

    /// Moves wait and a free unit is off shift: wake when the first such opens.
    fn wake_carriers(&mut self) {
        if self.carry.pending.is_empty() {
            return;
        }
        let off = self.carry.units.iter().filter(|u| u.busy.is_none()).filter_map(|u| self.carry.pools[u.pool].hours).filter(|h| !h.is_open(self.now));
        let at = off.map(|h| h.next_open(self.now)).fold(f64::INFINITY, f64::min);
        if at.is_finite() && at > self.now && at != self.carry.waking {
            self.carry.waking = at;
            self.events.push(at, Kind::Carriers);
        }
    }

    /// A released group leaves its plates' places for `node` (`hold.rs::go_on`): one move, from
    /// the farthest of them, that picks every plate up.
    pub(in super::super) fn carry_off(&mut self, job: Job, plates: &[Arrived], node: NodeId) {
        let leg = |a: &Arrived| self.layout.transit(a.origin, node);
        let far = plates.iter().max_by(|a, b| leg(a).total_cmp(&leg(b))).expect("a job travels from somewhere");
        let (job, loaded) = (Job { from: far.origin, ..job }, leg(far));
        let minutes = self.minutes_for(job, node);
        self.request_move(job, node, (minutes, loaded), plates.iter().map(|a| (a.origin, a.plate)).collect());
    }

    /// The plates a job carries: its own, or its step's for a multi-plate group.
    pub(in super::super) fn plates_of_job(&self, job: Job) -> Vec<u16> {
        job.plate.map_or_else(|| self.exps.get(job.exp).plan.steps[job.step as usize].plates.clone(), |p| vec![p])
    }

    /// What the carriers did over the run, `None` without them. Each kind's busy share is of the
    /// minutes its units were on shift.
    pub(super) fn carry_report(&mut self) -> Option<Carriers> {
        if !self.carry.on {
            return None;
        }
        let span = self.now;
        let mut kinds = std::mem::take(&mut self.carry.tally);
        for (c, p) in kinds.iter_mut().zip(&self.carry.pools) {
            c.working_minutes = c.count as f64 * p.hours.map_or(span, |h| h.open_minutes(0.0, span));
            c.busy_pct = if c.working_minutes > 0.0 { 100.0 * c.busy_minutes / c.working_minutes } else { 0.0 };
        }
        let (late_deliveries, late_minutes) = self.carry.late;
        Some(Carriers { kinds, late_deliveries, late_minutes, blocked_minutes: self.carry.blocked_minutes, hotels: self.hotel_report(), ..Carriers::default() })
    }
}
