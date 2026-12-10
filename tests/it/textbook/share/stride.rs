//! stride: Waldspurger & Weihl, "Stride Scheduling: Deterministic Proportional-Share Resource
//! Management" (MIT/LCS/TM-528, 1995). Client i holds t_i tickets, stride_i = L / t_i, and a
//! pass that starts at `global_pass + stride_i` when it joins. Each quantum goes to the client
//! with the minimum pass, whose pass then advances by its stride. Allocation is deterministic,
//! and each client's error against its exact share is bounded by O(1) quanta at all times.
//!
//! Lab form: client = experiment, resource = `Inc`, quantum = one step (10 min here), tickets
//! as set on the events.

use super::{INC, STEP, assert_saturated, incubations, newcomer, newcomer_gap, run_shares, two_to_one, two_to_one_balance, window};

/// Stride proportional share, deterministic. Scenario (`two_to_one`): four one-plate
/// experiments at t=0, 20 incubations + measurement each; tickets 200, 200, 100, 100.
///
/// By hand: strides 1, 1, 2, 2 (L = 200). Min-pass picks the two heavy clients twice for each
/// light one (A A B A A B ...), so each heavy gets 1/3 of `Inc` and each light 1/6; no client
/// needs two quanta in a row, so a trip back to storage (Q3) never costs a turn. With every
/// client within one quantum of its exact share, at EVERY prefix of the window
/// `|heavy - 2 x light| <= (1 + 1 + 2 + 2) x 10 = 60 min` (textbook simulation: 391 vs 180,
/// worst 31).
///
/// Today: the pass only moves on admission picks; at `Inc` the four rotate in pass order with
/// equal minutes, so the balance grows to hundreds of minutes.
#[test]
fn tickets_two_to_one_get_quanta_two_to_one_at_every_prefix() {
    let r = two_to_one("stride", 20);
    let w = window(&r, &[0, 1, 2, 3]);
    assert_saturated(&r, w, 40.0);
    let (worst, heavy, light) = two_to_one_balance(&r);
    assert!(
        worst <= 6.0 * STEP,
        "stride: quanta must follow tickets 2:1 within one quantum per client at every prefix; \
         heavy {heavy} vs light {light} min in {w:?}, worst prefix |heavy - 2 light| = {worst}"
    );
}

/// Stride with equal tickets is round robin. Scenario: three one-plate experiments at t=0,
/// 10 incubations + measurement each, 100 tickets each. Window: from the third one's first
/// arrival at `Inc` (~t=9.5) to the first final departure.
///
/// By hand: equal strides, so every client's pass advances by the same amount per quantum and
/// min-pass (ties by ready time) never serves a client twice before each other waiting client
/// has been served once: among slices starting in the window, any three consecutive are three
/// different experiments.
///
/// Today: experiment 0 gets the slices at 13.5 and 33.5 while experiment 2 has been waiting
/// since 9.5 (order 0,1,0,1,2,... before settling into a rotation).
#[test]
fn equal_tickets_alternate() {
    let r = run_shares("stride", (0..3).map(|_| incubations(0.0, 10)).collect(), &[100, 100, 100], 42);
    let w = window(&r, &[0, 1, 2]);
    assert_saturated(&r, w, 20.0);
    let seq: Vec<(usize, f64)> = r.at(INC).iter().filter(|v| v.start >= w.0 && v.start < w.1).map(|v| (v.experiment_id, v.start)).collect();
    let repeat = seq.windows(3).find(|t| t[0].0 == t[1].0 || t[1].0 == t[2].0 || t[0].0 == t[2].0);
    assert!(
        repeat.is_none(),
        "stride with equal tickets: each waiting client gets one quantum per round; in {w:?} the run \
         {repeat:?} serves one experiment twice in three slices"
    );
}

/// Stride join at global_pass. Scenario (`newcomer`): 0 and 1 (100 tickets) start at t=0 with
/// 30 incubations; 2 (100 tickets) arrives at t=200 with 20.
///
/// By hand: by t~203 the incumbents' passes have advanced ~10 quanta. The newcomer starts at
/// global_pass + stride, level with them, so it gets one quantum per round of three from its
/// arrival: at every prefix any two differ by at most `3 x 10 = 30 min`. Starting at pass 0
/// instead it would take ~10 quanta of catch-up first.
///
/// Today: the newcomer takes 7 slices in a row on arrival (203.5-273.5).
#[test]
fn a_late_joiner_starts_at_global_pass() {
    let r = newcomer("stride");
    let w = window(&r, &[0, 1, 2]);
    assert!(w.0 > 200.0, "the newcomer reaches Inc after its t=200 submission, got {w:?}");
    assert_saturated(&r, w, 30.0);
    let gap = newcomer_gap(&r);
    assert!(
        gap <= 3.0 * STEP,
        "stride: a joining client starts at global_pass and gets no burst of catch-up quanta; \
         worst pairwise prefix gap {gap} min in {w:?}"
    );
}
