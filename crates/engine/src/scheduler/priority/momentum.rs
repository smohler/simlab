// Rebuild slice 11: the old `MomentumScheduler` (a sum of ABSOLUTE free-at timestamps, which never
// fall, over a window of 20 calls) is deleted; [`Momentum`] reads the minutes outstanding on each
// bench over a window of TIME.

use crate::engine::core::{Entry, ExpView, NodeId};
use crate::scheduler::{compose, Init, RouteCtx, Scheduler, Served, Session};
use rand::RngCore;
use std::collections::VecDeque;

/// The window over which a bench's load trend is read, in simulated minutes.
pub const WINDOW: f64 = 60.0;

/// The weight of a rising bench's rise per instrument against the finish estimate.
pub const GAMMA: f64 = 1.0;

/// momentum, a simlab heuristic with no published algorithm (the nearest literature is adaptive
/// load sharing whose policy follows system load: Eager, Lazowska and Zahorjan 1986; Shivaratri,
/// Krueger and Singhal 1992). A ready step goes to the instrument of least `finish_est + GAMMA x
/// rise / size`, where `finish_est` is its earliest finish there and `rise` is how many minutes
/// MORE work is outstanding on the candidate's bench now than `WINDOW` = 60 minutes ago (never
/// negative: a falling bench pays nothing, so work may concentrate on a bench that is clearing),
/// per instrument. Both count only the bench's instruments that can SERVE the step (its class, and
/// its type where it names one), so other traffic is not its load. Outstanding work is the planned minutes of
/// every entry queued or in service there, counted when it joins an instrument and released when
/// its service ends or it leaves unserved. An idle lab has no load, so no trend and no hot bench; a
/// bench that has been loaded steadily for a whole window does not read as rising. `GAMMA` is 1
/// and `WINDOW` 60, fixed constants. Ties go to the lowest id; the discipline is FIFO.
///
/// Stated adaptation: work travelling to an instrument joins the bench's load when it arrives,
/// not when it is routed; a pinned entry a cloud refusal returns to its own queue keeps its load.
#[derive(Debug, Clone, Copy, Default)]
pub struct Momentum;

impl Scheduler for Momentum {
    fn name(&self) -> &'static str {
        "momentum"
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        Box::new(Load { loads: vec![Series::default(); init.graph.nodes.len()] })
    }
}

/// A bench's outstanding minutes as a step function of time: the level after each change.
#[derive(Debug, Clone, Default)]
struct Series {
    points: VecDeque<(f64, f64)>,
}

impl Series {
    fn level(&self) -> f64 {
        self.points.back().map_or(0.0, |p| p.1)
    }

    /// The level at `t`: after the last change at or before it, else 0.
    fn at(&self, t: f64) -> f64 {
        self.points.iter().rev().find(|p| p.0 <= t).map_or(0.0, |p| p.1)
    }

    /// `delta` minutes join (or leave) at `t`, forgetting what no query within a window of `t` can read.
    fn change(&mut self, t: f64, delta: f64) {
        let level = (self.level() + delta).max(0.0);
        self.points.push_back((t, level));
        while self.points.len() > 1 && self.points[1].0 <= t - WINDOW {
            self.points.pop_front();
        }
    }
}

/// One series per instrument.
#[derive(Clone)]
struct Load {
    loads: Vec<Series>,
}

impl Load {
    /// Minutes of work added over the window at `node`'s peers (its bench's instruments that
    /// can serve the step), per peer, never negative.
    fn rise(&self, ctx: &RouteCtx, node: NodeId) -> f64 {
        let (now, peers) = (ctx.now, ctx.lab.peers(node, ctx.wanted()));
        let (net, size) = peers.fold((0.0, 0usize), |(m, k), n| (m + self.loads[n].level() - self.loads[n].at(now - WINDOW), k + 1));
        net.max(0.0) / size.max(1) as f64
    }
}

impl Session for Load {
    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        compose::argmin(ctx.candidates, |c| c.finish_est + GAMMA * self.rise(ctx, c.node))
    }

    fn on_enqueue(&mut self, entry: &Entry, at: NodeId, _exp: &ExpView) {
        self.loads[at].change(entry.ready, entry.minutes);
    }

    fn on_complete(&mut self, served: &Served) {
        if served.performed || !served.entry.pinned() {
            self.loads[served.node].change(served.end, -served.entry.minutes);
        }
    }

    fn on_withdraw(&mut self, entry: &Entry, at: NodeId, now: f64) {
        self.loads[at].change(now, -entry.minutes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The level is a step function of time; a query inside the window reads the change before it.
    #[test]
    fn a_series_reads_its_level_at_any_time() {
        let mut s = Series::default();
        s.change(10.0, 50.0);
        s.change(40.0, -20.0);
        assert_eq!((s.at(5.0), s.at(10.0), s.at(39.0), s.at(40.0), s.level()), (0.0, 50.0, 50.0, 30.0, 30.0));
    }

    /// Changes older than a window can no longer be asked about, and one level survives to answer
    /// the query at the window's edge.
    #[test]
    fn a_series_forgets_what_no_window_can_read() {
        let mut s = Series::default();
        (0..100).for_each(|i| s.change(f64::from(i) * 10.0, 1.0));
        assert!(s.points.len() <= 8, "{} points kept", s.points.len());
        assert_eq!(s.at(990.0 - WINDOW), 94.0);
    }

    /// A level never goes below zero.
    #[test]
    fn a_series_never_goes_negative() {
        let mut s = Series::default();
        s.change(1.0, -5.0);
        assert_eq!(s.level(), 0.0);
    }
}
