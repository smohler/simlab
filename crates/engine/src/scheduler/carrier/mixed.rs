//! mixed: for labs where some instruments have a plate hotel (`hotel = b`) and others none. It
//! prices each candidate by whether a plate can wait at its door, with the costs of the rules
//! that price each kind of destination: ewr's (`priced/ewr.rs`) where the hotel has a free place,
//! car's (`car.rs`) where a carrier must hold the plate until the instrument frees.
//!
//! - **Carrier order, admission, storage placement:** car's (ucf's carrier order, which counts a
//!   hotel's free slots as places where a unit need not hold; srtf's admission; `place.rs`).
//! - **Dispatch:** an instrument with a hotel serves the waiting entry of least prw key `K_x`
//!   (prw's order, `prw.rs`); any other (one without a hotel, storage) serves as car does
//!   (srtf's order).
//! - **Routing:** when a step of `e` is ready at `o` at `t`, each candidate `i` is priced:
//!   - if `i` has a hotel with a free place for the step's plates, `Δ_i` is ewr's cost
//!     `S_i + p_ie + p_ie x sum over J_i of K_e / K_x`, with the arrival `t + τ_i` replaced by
//!     `g_i + τ_oi`, `g_i` the earliest a unit serving the benches of `o` and `i` can reach `o`, as
//!     car computes it (`car::arrival`; `t` when every plate already stands at `i`);
//!   - otherwise `Δ_i` is car's cost `Γ_i` (`Places::cost`).
//!
//!   A FREE PLACE, at the instant of routing, as ucf counts one: the hotel's slots, less those its
//!   finished plates take and those of the plates waiting in it to go in (queued there and not
//!   held at its door by a unit), leave room for the step's plates. Plates routed there and still
//!   travelling are not in the hotel yet and take no place.
//!
//!   The step goes to the least `Δ_i`. Ties: when every candidate tied at the least cost is
//!   priced by ewr's cost, to the earliest start as fcfs counts it, then the lowest id (ewr's
//!   tie); otherwise to the first of them in candidate order (car's tie).
//!
//! Both costs are the planned finish of the step plus a charge in minutes: ewr's for the waiting
//! entries the step overtakes at a hotel; car's for a move only a person can make and the wait for
//! a carrier after the step at a bare instrument. With no hotel anywhere it is car; with a free
//! hotel place at every instrument and every unit free where it is needed at no transit, its
//! routing is ewr's and its dispatch at every instrument with a hotel prw's.

use super::car::{arrival, Places};
use super::ucf::has_room;
use crate::engine::core::{Entry, ExpId, ExpView, Job, LabState, NodeId, Visit};
use crate::scheduler::priced::{ewr_cost, Keys, PricedOrder};
use crate::scheduler::{AdmitCtx, Candidate, CarryCtx, Init, PickCtx, RouteCtx, Scheduler, Session};
use rand::RngCore;
use std::cell::OnceCell;

/// The rule.
#[derive(Debug, Clone, Copy)]
pub struct Mixed;

impl Scheduler for Mixed {
    fn name(&self) -> &'static str {
        "mixed"
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        Box::new(Both { car: Places::default(), priced: PricedOrder::new(init.graph) })
    }
}

/// car's session (its places, its order, admission, carrier order and placement) and prw's order.
#[derive(Clone)]
struct Both {
    car: Places,
    priced: PricedOrder,
}

impl Session for Both {
    fn route(&self, ctx: &RouteCtx, rng: &mut dyn RngCore) -> NodeId {
        if ctx.visit == Visit::Retrieve {
            return self.car.route(ctx, rng);
        }
        self.choose(ctx)
    }

    fn pick(&self, ctx: &PickCtx, rng: &mut dyn RngCore) -> usize {
        if has_hotel(ctx.lab, ctx.node) { self.priced.least_key(ctx) } else { self.car.pick(ctx, rng) }
    }

    fn admit(&self, ctx: &AdmitCtx, rng: &mut dyn RngCore) -> usize {
        self.car.admit(ctx, rng)
    }

    fn carry(&self, ctx: &CarryCtx) -> usize {
        self.car.carry(ctx)
    }

    fn on_route(&mut self, job: &Job, to: NodeId, now: f64) {
        self.car.on_route(job, to, now);
    }

    fn on_enqueue(&mut self, entry: &Entry, at: NodeId, exp: &ExpView) {
        self.car.on_enqueue(entry, at, exp);
    }

    fn on_leave(&mut self, exp: ExpId, now: f64) {
        self.car.on_leave(exp, now);
    }
}

impl Both {
    /// The candidate of least `Δ_i` (see the module's documentation).
    fn choose(&self, ctx: &RouteCtx) -> NodeId {
        let origins = self.car.origins(ctx);
        let keys = OnceCell::new();
        let keyed = || keys.get_or_init(|| self.keys(ctx));
        let price = |c: &Candidate| {
            if free_place(ctx.lab, c.node, ctx.plates) {
                (ewr_cost(&keyed().0, keyed().1, ctx, c, arrival(ctx, c, &origins)), true)
            } else {
                (self.car.cost(ctx, c, &origins), false)
            }
        };
        let priced: Vec<(f64, bool)> = ctx.candidates.iter().map(price).collect();
        ctx.candidates[least(ctx.candidates, &priced)].node
    }

    /// Every experiment's key at the pools' prices now, and the routed experiment's own.
    fn keys<'a>(&'a self, ctx: &'a RouteCtx) -> (Keys<'a>, f64) {
        let keys = Keys::new(self.priced.pools.prices(ctx.lab, ctx.now), ctx.exps);
        let mine = keys.prices().key(ctx.exp);
        (keys, mine)
    }
}

/// The index of the least cost in `priced` (`(cost, priced by ewr's cost)` per candidate). Ties:
/// ewr's (earliest start, then lowest id) when every tied candidate is priced by ewr's cost, else
/// car's (the first in candidate order).
fn least(candidates: &[Candidate], priced: &[(f64, bool)]) -> usize {
    let best = priced.iter().map(|p| p.0).min_by(f64::total_cmp).expect("a step has a candidate");
    let tied: Vec<usize> = (0..priced.len()).filter(|&i| priced[i].0.total_cmp(&best).is_eq()).collect();
    if !tied.iter().all(|&i| priced[i].1) {
        return tied[0];
    }
    let key = |&i: &usize| (candidates[i].start_est, candidates[i].node);
    *tied.iter().min_by(|a, b| key(a).0.total_cmp(&key(b).0).then(key(a).1.cmp(&key(b).1))).expect("one tied")
}

/// Has `node` a hotel?
fn has_hotel(lab: &LabState, node: NodeId) -> bool {
    lab.graph.nodes[node].ops.hotel.is_some()
}

/// Has `node` a hotel with a free place for `plates` more now, as ucf counts one (`has_room`):
/// its slots, less its finished plates and the plates waiting in it to go in, leave room?
fn free_place(lab: &LabState, node: NodeId, plates: u16) -> bool {
    has_hotel(lab, node) && has_room(lab, node, plates)
}
