//! cfs: the Completely Fair Scheduler (Molnar, Linux 2.6.23, 2007;
//! Documentation/scheduler/sched-design-CFS.rst). Each runnable task's vruntime advances by
//! its ACTUAL runtime x NICE_0_LOAD / weight; the CPU goes to the runnable task with the
//! smallest vruntime; a new or waking task is placed at `max(own, min_vruntime - slack)`
//! (`place_entity`, START_DEBIT adding one slice for a new task). Over any interval in which
//! tasks stay runnable, CPU time is proportional to weight.
//!
//! Lab form: task = experiment, CPU = `Inc`, runtime = the real minutes a step occupied
//! `Inc`, weight = tickets, preemption only at step boundaries (one slice = one step).

use super::{STEP, assert_saturated, newcomer, newcomer_gap, two_to_one, two_to_one_balance, window};

/// CFS proportional share. Scenario (`two_to_one`): four one-plate experiments at t=0, each
/// 20 incubations + measurement = 21 ten-minute slices on the one incubator; 0 and 1 weigh
/// 200, 2 and 3 weigh 100. Window: from the last first-arrival at `Inc` to the first final
/// departure from it, so all four always have a slice left.
///
/// By hand: a 10-min slice adds 5 to a heavy vruntime and 10 to a light one, so the min-vruntime
/// pick serves the heavy pair twice as often (A A B A A B ...), each heavy experiment getting
/// 1/3 of `Inc`, each light 1/6. No experiment needs two slices in a row (largest share 1/3),
/// so a plate's trip back to storage between steps (Q3) never costs it a turn. Each task lags
/// its fluid share by at most one slice, so at EVERY prefix of the window
/// `|heavy - 2 x light| <= (1 + 1 + 2 + 2) x 10 = 60 min`. A simulation of the textbook rule on
/// this scenario gives 401 vs 200 min, worst prefix balance 1 min.
///
/// Today: cfs never charges runtime; at `Inc` the four rotate in the engine's pass order
/// (0,1,2,3,0,1,2,3, ...), so heavy and light get equal minutes and the balance grows to
/// hundreds of minutes.
#[test]
fn weights_two_to_one_get_instrument_minutes_two_to_one() {
    let r = two_to_one("cfs", 20);
    let w = window(&r, &[0, 1, 2, 3]);
    assert_saturated(&r, w, 40.0);
    let (worst, heavy, light) = two_to_one_balance(&r);
    assert!(
        worst <= 6.0 * STEP,
        "CFS: instrument minutes must follow weight 2:1 within one slice per task; \
         heavy {heavy} vs light {light} min in {w:?}, worst prefix |heavy - 2 light| = {worst}"
    );
}

/// CFS newcomer placement (`place_entity`). Scenario (`newcomer`): 0 and 1 (weight 100 each)
/// start at t=0 with 30 incubations; 2 (weight 100) is submitted at t=200 with 20. Window:
/// from 2's first arrival at `Inc` (~t=203.5) to the first final departure.
///
/// By hand: at t~203 the two incumbents have each run ~100 min, vruntime ~100. The newcomer
/// is placed at min_vruntime (~100, plus at most one START_DEBIT slice), so from its arrival
/// all three get 1/3 of `Inc`; at every prefix any two of them differ by at most
/// one slice each plus the debit, `<= 3 x 10 = 30 min` (textbook simulation: worst 10-20).
/// Placed at vruntime 0 instead, it would take every slice it was present for until it had
/// caught up ~100 min.
///
/// Today: the newcomer takes 7 consecutive slices on arrival (203.5-273.5), i.e. it
/// monopolises the instrument to catch up, which is what placement exists to prevent.
#[test]
fn a_newcomer_starts_at_min_vruntime_and_does_not_monopolise() {
    let r = newcomer("cfs");
    let w = window(&r, &[0, 1, 2]);
    assert!(w.0 > 200.0, "the newcomer reaches Inc after its t=200 submission, got {w:?}");
    assert_saturated(&r, w, 30.0);
    let gap = newcomer_gap(&r);
    assert!(
        gap <= 3.0 * STEP,
        "CFS place_entity: a newcomer starts at min_vruntime, so equal weights share Inc evenly \
         from its arrival; worst pairwise prefix gap {gap} min in {w:?}"
    );
}
