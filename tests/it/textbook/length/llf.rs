//! llf: Least Laxity First / Least Slack Time (Mok 1983, MIT PhD thesis; Dertouzos and
//! Mok, IEEE TSE 15(12), 1989; Jane W. S. Liu, *Real-Time Systems*, 2000, sec. 6.3).
//! Laxity of job i at t is d_i - t - e_i(t), with e_i(t) its REMAINING execution; the ready
//! job with the least laxity runs, preemptively. A served job's e falls, so its laxity
//! rises relative to a waiting job's: laxity order CROSSES OVER as work is done, which is
//! what separates LLF from EDF (deadline order never changes).
//!
//! Lab mapping (BRIEF): re-evaluated at each step boundary (non-strict LST), preemption
//! only between steps. Remaining = declared minutes of the steps not yet done; the margins
//! survive adding the 1-min measurement and 2-min return (Q5). At one instant `now` is
//! common to every candidate, so it cancels (the audit's skeptic): the crossover comes
//! from the remaining-work decrement alone. A missing deadline means +infinity.
//!
//! Today (audit, group `preemptive`): remaining is a `service_time` label or the step-count
//! proxy, lowered by the same 15 per pass for every flight, so the laxity order of two
//! flights never changes; a missing deadline becomes `arrival + 2 x proxy`; the node leg
//! is argmax(busy).

use super::{assert_waiting, deadline, liquid_end, run, step};
use crate::harness::chain;

/// The laxity order crosses over because one job's remaining work dropped, so LLF picks
/// the job EDF would not.
///
/// Scenario: blocker E0 (300 min, no deadline) holds `Inc` 4-304. J = E1, deadline 400: a
/// 100-min liquid step (8-108), then a 10-min incubation, waiting at `Inc` from 108.
/// K = E2, deadline 420: one 60-min incubation submitted 150, waiting from 154.
///
/// By hand at 304: laxity(J) = 400 - 304 - 10 = 86 (83 with measure and return);
/// laxity(K) = 420 - 304 - 60 = 56 (53). K runs 304-364, then J (laxity 400-364-13 = 23)
/// 364-374, J's measurement, K's; J finishes about 377 <= 400, K about 379 <= 420. Had J's
/// remaining NOT dropped by its 100 done minutes, laxity(J) = 400 - 304 - 110 = -14 < 56
/// and J would go first: the crossover is the decrement. E0's measurement (no deadline,
/// laxity +infinity) goes last. EDF (400 < 420) runs J first.
///
/// Today: J 305-315, then K 315-375 (the EDF order).
#[test]
fn laxity_crosses_over_as_remaining_work_drops() {
    let jobs = vec![
        chain(0.0, &[("Single/Long", 300.0)]),
        deadline(chain(1.0, &[("Multi/Short", 100.0), ("Single/Long", 10.0)]), 400.0),
        deadline(chain(150.0, &[("Single/Long", 60.0)]), 420.0),
    ];
    let r = run("llf", jobs);
    let free = step(&r, "Inc", 0).end;
    assert_eq!(free, 304.0, "precondition: the blocker frees Inc at 304");
    assert!(liquid_end(&r, 1) <= free, "precondition: J's 100-min liquid step is done before 304");
    assert_waiting(&r, "Inc", &[1, 2], free);
    let (j, k) = (step(&r, "Inc", 1).start, step(&r, "Inc", 2).start);
    assert!(k < j, "LLF: K (laxity 56) must take Inc before J (laxity 86 once its liquid work is done); got K at {k}, J at {j}");
}

/// A missing deadline is +infinity laxity: such a job yields to any job with a deadline.
///
/// Scenario: blocker E0 (300 min) holds `Inc` 4-304. N = E1: 10 min, no deadline, waiting
/// from 9. D = E2: 100 min, deadline 2000, waiting from 14.
///
/// By hand at 304: laxity(D) = 2000 - 304 - 100 = 1596 (1593); laxity(N) = +infinity. D
/// runs 304-404. Only then N and E0's measurement, both +infinity, in FIFO order (Q2).
///
/// Today: N runs first (305-315), its fallback deadline `arrival + 2 x proxy` being early.
#[test]
fn a_missing_deadline_has_infinite_laxity() {
    let jobs = vec![chain(0.0, &[("Single/Long", 300.0)]), chain(5.0, &[("Single/Long", 10.0)]), deadline(chain(10.0, &[("Single/Long", 100.0)]), 2000.0)];
    let r = run("llf", jobs);
    let free = step(&r, "Inc", 0).end;
    assert_eq!(free, 304.0, "precondition: the blocker frees Inc at 304");
    assert_waiting(&r, "Inc", &[1, 2], free);
    let (n, d) = (step(&r, "Inc", 1).start, step(&r, "Inc", 2).start);
    assert!(d < n, "LLF: the job with a deadline (finite laxity) must start before the one without (+infinity); got D at {d}, N at {n}");
}
