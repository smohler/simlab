//! A rule made of a key (rebuild slice 5a, ENGINE_PLAN 2.3): [`Keyed`] orders an instrument's
//! queue by `pick(entry, its experiment, now)` and the backlog by `admit(experiment, now)`, the
//! least first or the greatest first, ties FIFO (`compose`), and routes with `route`. It holds
//! no state, so it is its own session.
//!
//! Most of the 29 rules are one such key over the live views (sjf: least `work_total`; edf:
//! earliest deadline; priority: greatest priority), each a short factory over this type.
//!
//! [`Routed`] (rebuild slice 11, moved here from its own file at the directory limit) is the other
//! shape: a rule that is only a router, FIFO everywhere else (balanced, shortestqueue, mct).

use super::compose;
use super::context::{AdmitCtx, PickCtx, RouteCtx};
use super::inputs::{Input, Need};
use super::session::{Init, Scheduler, Session};
use crate::engine::core::{Entry, ExpView, NodeId};
use rand::RngCore;

/// Which end of the key is served first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Min,
    Max,
}

pub type PickKey = fn(&Entry, &ExpView, f64) -> f64;
pub type AdmitKey = fn(&ExpView, f64) -> f64;
pub type Router = fn(&RouteCtx, &mut dyn RngCore) -> NodeId;

/// A rule that is a key, a direction and a router.
#[derive(Clone, Copy)]
pub struct Keyed {
    pub name: &'static str,
    pub pick: PickKey,
    pub admit: AdmitKey,
    pub dir: Dir,
    pub route: Router,
    pub needs: &'static [(Input, Need)],
}

impl Scheduler for Keyed {
    fn name(&self) -> &'static str {
        self.name
    }

    fn needs(&self) -> &'static [(Input, Need)] {
        self.needs
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(*self)
    }
}

impl Session for Keyed {
    fn route(&self, ctx: &RouteCtx, rng: &mut dyn RngCore) -> NodeId {
        (self.route)(ctx, rng)
    }

    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        match self.dir {
            Dir::Min => compose::keyed_min(ctx, self.pick),
            Dir::Max => compose::keyed_max(ctx, self.pick),
        }
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        match self.dir {
            Dir::Min => compose::admit_min(ctx, self.admit),
            Dir::Max => compose::admit_max(ctx, self.admit),
        }
    }
}

/// A rule that is only a router: the discipline and admission are FIFO (Q2). It holds no state,
/// so it is its own session.
#[derive(Clone, Copy)]
pub struct Routed {
    pub name: &'static str,
    pub route: fn(&RouteCtx) -> NodeId,
}

impl Scheduler for Routed {
    fn name(&self) -> &'static str {
        self.name
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(*self)
    }
}

impl Session for Routed {
    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        (self.route)(ctx)
    }
}
