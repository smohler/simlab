//! The wall-clock budget as the engine sees it (S-114): a spent one stops ADMISSION, an
//! unspent one changes nothing. `Real` at `time_factor 0` never sleeps, so these cost no
//! wall time and the only thing under test is the deadline.

use crate::demand;
use crate::engine::runner::run_with_clock;
use crate::engine::types::Results;
use crate::graph::Graph;
use crate::parameters::Parameters;
use crate::scheduler::Random;
use crate::transport::{Clock, Real, Virtual};

/// A clock with nothing left, without spending a second to get there. `Real::within(0)` is
/// unbounded, so a spent `Real` costs real sleeping — and what the engine owes is a response to
/// `exhausted`, whatever measured it.
#[derive(Default)]
struct Spent(Virtual);

impl Clock for Spent {
    fn now(&self) -> f64 {
        self.0.now()
    }

    fn advance_to(&mut self, t: f64) {
        self.0.advance_to(t);
    }

    fn exhausted(&self) -> bool {
        true
    }
}

fn walked(clock: &mut dyn Clock) -> Results {
    let p = Parameters::default();
    let g = Graph::build(&p);
    let events = demand::generate(&p, 42);
    run_with_clock(&g, &p, &events, 42, &Random, clock)
}

/// The deadline stops arrivals being admitted, and the loop still terminates — the queue and
/// the flights drain, which is why `completed` equals `total` on a clamped run too.
#[test]
fn a_run_allowed_no_seconds_admits_nothing_and_still_finishes() {
    let r = walked(&mut Spent::default());
    assert_eq!(r.total, 0, "the budget was spent before the first tick");
    assert_eq!(r.completed, r.total, "whatever was admitted also finished");
}

/// The other side of the boundary, and the one that matters for every default run: a budget
/// nothing came close to spending must leave the run identical to an unbudgeted one.
#[test]
fn an_unspent_budget_leaves_the_run_exactly_as_it_was() {
    let budgeted = walked(&mut Real::new(0.0).within(3600));
    let plain = walked(&mut Real::new(0.0));
    assert_eq!((budgeted.total, budgeted.completed), (plain.total, plain.completed));
    assert_eq!(budgeted.avg_time, plain.avg_time, "and not one metric moved");
}
