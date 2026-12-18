// Rebuild slice 11: the old `AdaptiveScheduler` (an absolute free-at timestamp inflated by
// cumulative pick counts, so late in the week it chose a busy instrument over an idle one) is
// deleted; [`Adaptive`] scores minutes relative to the decision's clock.

use crate::engine::core::NodeId;
use crate::scheduler::{compose, Init, RouteCtx, Scheduler, Served, Session};
use rand::RngCore;

/// The half-life of an instrument's recent usage, in simulated minutes.
pub const HALF_LIFE: f64 = 60.0;

/// The weight of recent usage against the start estimate: minutes for minutes.
pub const ALPHA: f64 = 1.0;

/// adaptive, a simlab heuristic with no published algorithm ("routes experiments away from
/// overloaded nodes, and away from hot spots"). A ready step goes to the instrument of least
/// `start_est + ALPHA x usage`, where `start_est` is when the step could start there (the later
/// of its arrival and the end of everything ahead) and `usage` is that instrument's recent BUSY
/// minutes: every finished service adds its minutes and every minute since discounts them by half
/// every `HALF_LIFE` = 60 minutes (exactly: a service of `m` minutes ending at `t` leaves
/// `(H / ln 2) (1 - 2^(-m / H))` at `t`, close to `m` when short). A service still running is
/// already in `start_est`, and a refused or abandoned one adds nothing. The usage term breaks
/// near-ties toward the instrument that has worked less lately; it never outweighs a long queue.
/// `ALPHA` is 1 and `HALF_LIFE` 60, fixed constants. Everything is in minutes relative to now, so
/// the choice does not depend on the time of week. Ties go to the lowest id; the discipline is FIFO.
#[derive(Debug, Clone, Copy, Default)]
pub struct Adaptive;

impl Scheduler for Adaptive {
    fn name(&self) -> &'static str {
        "adaptive"
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        Box::new(Usage { at: vec![(0.0, 0.0); init.graph.nodes.len()] })
    }
}

/// Per instrument: its usage as of a time.
#[derive(Clone)]
struct Usage {
    at: Vec<(f64, f64)>,
}

impl Usage {
    /// Node `n`'s usage at `now` (never before the time it was last updated).
    fn of(&self, n: NodeId, now: f64) -> f64 {
        let (u, t) = self.at[n];
        u * discount(now - t)
    }
}

/// The factor `minutes` of age leave on a usage.
fn discount(minutes: f64) -> f64 {
    0.5f64.powf(minutes.max(0.0) / HALF_LIFE)
}

impl Session for Usage {
    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        compose::argmin(ctx.candidates, |c| c.start_est + ALPHA * self.of(c.node, ctx.now))
    }

    fn on_complete(&mut self, served: &Served) {
        if !served.performed {
            return;
        }
        let added = HALF_LIFE / std::f64::consts::LN_2 * (1.0 - discount(served.minutes));
        self.at[served.node] = (self.of(served.node, served.end) + added, served.end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A usage halves every `HALF_LIFE` minutes and never grows.
    #[test]
    fn usage_halves_every_half_life() {
        assert_eq!(discount(0.0), 1.0);
        assert!((discount(HALF_LIFE) - 0.5).abs() < 1e-12);
        assert!((discount(2.0 * HALF_LIFE) - 0.25).abs() < 1e-12);
        assert_eq!(discount(-5.0), 1.0, "a query before the last update reads it undecayed");
    }

    /// A short service adds about its minutes; a long one saturates at `H / ln 2`, the steady
    /// state of working every minute.
    #[test]
    fn a_service_adds_its_decayed_minutes() {
        let added = |m: f64| HALF_LIFE / std::f64::consts::LN_2 * (1.0 - discount(m));
        assert!((added(0.5) - 0.5).abs() < 0.01);
        assert!(added(1e6) < HALF_LIFE / std::f64::consts::LN_2 + 1e-9);
        assert!(added(60.0) < 60.0 && added(60.0) > 40.0);
    }
}
