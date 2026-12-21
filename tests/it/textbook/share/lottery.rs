//! lottery: Waldspurger & Weihl, "Lottery Scheduling: Flexible Proportional-Share Resource
//! Management" (OSDI 1994). At each scheduling quantum a winning ticket is drawn uniformly
//! among the tickets of the clients that can run, and its holder runs for the quantum. The
//! expected share of the resource is proportional to tickets; any client holding tickets has
//! a nonzero chance at every draw, so none starves.
//!
//! Lab form: client = experiment, resource = `Inc`, quantum = one step, the draw is among the
//! experiments with a step waiting for `Inc` when it frees, from an rng derived from the
//! run's seed.

use super::{INC, LAB, assert_saturated, incubations, prefixes, run_shares, window};
use crate::harness::{Run, file, run_with};

/// Ticket-proportional share, statistically. Scenario: 16 one-plate experiments at t=0, each 24
/// incubations + measurement (25 ten-minute slices); 0..7 hold 200 tickets, 8..15 hold 100.
/// Seeds 1..8, minutes on `Inc` summed per class over each seed's all-backlogged window.
///
/// By hand: each draw among the waiting experiments picks a heavy one with probability
/// `tickets_heavy / tickets_waiting`. If the plate that just finished is away in storage at
/// the draw (Q3), the draw is among the other 15: P(heavy) = 14/22 after a heavy slice and
/// 16/23 after a light one, a stationary heavy fraction of 0.657, ratio 1.91; with the plate
/// present the ratio is exactly 2. Each window holds ~250+ slices, ~2000 over 8 seeds, so the
/// heavy fraction has s.d. ~0.011 and the ratio ~0.09. Tolerance: ratio in [1.6, 2.4] (> 3 s.d.
/// either way). A simulation of the textbook rule gives 1.90 and 1.98 for the two cases.
///
/// Today: the draw happens once per experiment at admission; at `Inc` the experiments rotate in
/// pass order, ratio ~1.
#[test]
fn instrument_minutes_follow_tickets() {
    let (heavy, light) = (1..=8).map(class_minutes).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    let ratio = heavy / light;
    assert!(
        (1.6..=2.4).contains(&ratio),
        "lottery: expected instrument share is proportional to tickets (2:1); over 8 seeds heavy {heavy} \
         vs light {light} min, ratio {ratio:.2}"
    );
}

/// One seed of the 8 + 8 scenario: (heavy, light) `Inc` minutes in its all-backlogged window.
fn class_minutes(seed: u64) -> (f64, f64) {
    let tickets: Vec<usize> = (0..16).map(|i| if i < 8 { 200 } else { 100 }).collect();
    let r = run_shares("lottery", (0..16).map(|_| incubations(0.0, 24)).collect(), &tickets, seed);
    let ids: Vec<usize> = (0..16).collect();
    let w = window(&r, &ids);
    assert_saturated(&r, w, 100.0);
    let last = prefixes(&r, &ids, w).pop().expect("visits");
    (last[..8].iter().sum(), last[8..].iter().sum())
}

/// The draw comes from the run's seed. Scenario: three one-plate experiments at t=0, 10
/// incubations + measurement each, 100 tickets each; seeds 1..8.
///
/// By hand: at every `Inc` boundary in the window two or three experiments are waiting with
/// equal tickets, so each draw is a fair coin (or die) over them; ~25 such draws per run make
/// two seeds' sequences equal with probability ~2^-25, so 8 seeds give at least 2 different
/// `Inc` orders (almost surely 8).
///
/// Today: the queue rng is seeded with a constant (0x10770ACE), the lab is deterministic, and
/// every seed gives the same `Inc` order.
#[test]
fn a_different_seed_draws_a_different_sequence() {
    let orders: Vec<Vec<usize>> = (1..=8).map(|seed| three_equal(seed).order_at(INC)).collect();
    let r = three_equal(1);
    assert_saturated(&r, window(&r, &[0, 1, 2]), 20.0);
    let mut distinct = orders.clone();
    distinct.sort();
    distinct.dedup();
    assert!(distinct.len() >= 2, "lottery: the draw sequence must follow the run seed; 8 seeds gave one Inc order {:?}", orders[0]);
}

fn three_equal(seed: u64) -> Run {
    run_shares("lottery", (0..3).map(|_| incubations(0.0, 10)).collect(), &[100; 3], seed)
}

/// No starvation. Scenario: 20 experiments at t=0, 100 tickets each, alternating in the file:
/// even ids are 4-plate experiments (one 30-min incubation of all four plates), odd ids are
/// 1-plate experiments (four 7.5-min incubations). Storage holds 4 plates, so a 4-plate
/// experiment can only enter an empty facility. Rank = the order of each experiment's first
/// retrieval from the hotel (1..20). Seeds 1..8.
///
/// By hand: equal tickets mean equal chances, whatever an experiment's size. If the gate draws
/// and the winner is SERVED (it waits for room; it is never discarded and redrawn), the
/// admission order is a uniform random permutation: the 4-plate class's mean rank is 10.5,
/// s.d. 1.3 per seed, 0.47 over 8. If the gate is FIFO with the rule applied at the
/// instruments, the ranks are 1,3,...,19, mean 10. Tolerance: |mean - 10.5| <= 2.
///
/// Today: a winner that does not fit is discarded and the draw repeated each pass, so a 4-plate
/// experiment only gets in when no 1-plate one is left: ranks ~11..20, mean ~15.
#[test]
fn a_large_experiment_is_not_starved() {
    let mean = (1..=8).map(|seed| big_mean_rank(&mixed_sizes(seed))).sum::<f64>() / 8.0;
    assert!(
        (mean - 10.5).abs() <= 2.0,
        "lottery is starvation-free: equal tickets, equal expected rank; 4-plate mean admission rank {mean:.2} of 1..20"
    );
}

/// The 4-plate class's mean admission rank in one run, after checking the gate really queued.
fn big_mean_rank(r: &Run) -> f64 {
    let first_done = (0..20).map(|i| r.finish(i)).fold(f64::INFINITY, f64::min);
    let late = (0..20).filter(|&i| r.of(i)[0].start > first_done).count();
    assert!(late >= 10, "precondition: at least 10 experiments wait at the storage gate, got {late}");
    let ranks = admission_ranks(r);
    (0..20).step_by(2).map(|i| ranks[i] as f64).sum::<f64>() / 10.0
}

fn mixed_sizes(seed: u64) -> Run {
    let big = serde_json::json!({ "samples": 4, "steps": [{ "kind": "Single/Long", "samples": [0, 1, 2, 3], "deps": [], "duration": 30.0 }] });
    let small = crate::harness::chain(0.0, &[("Single/Long", 7.5); 4]);
    let exps = (0..20).map(|i| if i % 2 == 0 { big.clone() } else { small.clone() }).collect();
    run_with("lottery", LAB, &file(exps), seed, |p, ev| {
        p.storage_capacity = 4;
        ev.iter_mut().for_each(|e| e.tickets = Some(100));
    })
}

/// Each experiment's 1-based rank by its first start at the hotel (its admission).
fn admission_ranks(r: &Run) -> Vec<usize> {
    let mut firsts: Vec<(f64, usize)> = (0..20).map(|i| (r.of(i)[0].start, i)).collect();
    firsts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut ranks = vec![0; 20];
    firsts.iter().enumerate().for_each(|(k, &(_, i))| ranks[i] = k + 1);
    ranks
}
