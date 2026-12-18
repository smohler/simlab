//! ldr's arithmetic, worked by hand: the reductions of its cost, the reach factor against a
//! numerical integral, and the overtaking rate on a synthetic history of joins.

use super::history::{window_start, Joined, WINDOW};
use super::lasting::{Insertion, Item};
use super::reach::{density, normal, reach, tails, Rates};
use crate::parameters::Hours;
use std::collections::VecDeque;

fn item(key: f64, minutes: f64, avail: f64) -> Item {
    Item { key, minutes, avail, hours: Hours::default() }
}

/// With reach and persistence 1 and no other bound the cost is the rise in the sum of completion
/// times. By hand: free at 10, queued keys 1, 3, 5 of 4, 6 and 2 minutes start at 10, 14 and 20
/// (completions 14 + 20 + 22 = 56). The entry (key 2, 5 minutes) goes second: 10, 14 (it), 19,
/// 25, completions 14 + 19 + 25 + 27 = 85. Its finish 19 plus the delays 5 + 5 is 29 = 85 - 56.
#[test]
fn with_full_shares_the_cost_is_the_rise_in_the_sum_of_completions() {
    let queue = [item(1.0, 4.0, 0.0), item(3.0, 6.0, 0.0), item(5.0, 2.0, 0.0)];
    let insertion = Insertion::new(10.0, &queue, item(2.0, 5.0, 10.0));
    assert_eq!((insertion.before.clone(), insertion.start()), (vec![10.0, 14.0, 20.0], 14.0));
    assert_eq!(insertion.cost(5.0, f64::NEG_INFINITY, |_, _| 1.0), 29.0);
}

/// With full shares and equal minutes the cost is the start after all the work there plus the
/// entry's own minutes, wherever its key puts it: earliest start, when nothing is travelling.
#[test]
fn with_full_shares_and_equal_minutes_the_cost_is_the_work_there() {
    let queue = [item(1.0, 5.0, 0.0), item(3.0, 5.0, 0.0), item(5.0, 5.0, 0.0)];
    for key in [0.5, 2.0, 4.0, 9.0] {
        let cost = Insertion::new(10.0, &queue, item(key, 5.0, 10.0)).cost(5.0, f64::NEG_INFINITY, |_, _| 1.0);
        assert_eq!(cost, 10.0 + 15.0 + 5.0, "key {key}");
    }
}

/// The later of the entry's finish and the bound its experiment's other entries set counts, and
/// a share scales each delay: bound 40 against a finish of 19, plus half of 5 + 5.
#[test]
fn the_bound_and_the_shares_enter_the_cost() {
    let queue = [item(1.0, 4.0, 0.0), item(3.0, 6.0, 0.0), item(5.0, 2.0, 0.0)];
    let insertion = Insertion::new(10.0, &queue, item(2.0, 5.0, 10.0));
    assert_eq!(insertion.cost(5.0, 40.0, |_, _| 0.5), 45.0);
}

/// Starts fall in the instrument's hours. Hours 08:00 to 18:00, free at 17:00 (1020) with a
/// 50-min entry queued: it starts at 17:00. A 60-min entry of smaller key inserted ahead takes
/// 17:00 to 18:00, and the queued one starts when the instrument opens again, 08:00 the next day
/// (1920): its delay is mostly closed time.
#[test]
fn starts_fall_in_the_hours() {
    let hours = Hours::of(8.0, 18.0);
    let late = Item { key: 2.0, minutes: 50.0, avail: 0.0, hours };
    let early = Item { key: 1.0, minutes: 60.0, avail: 0.0, hours };
    let insertion = Insertion::new(1020.0, &[late], early);
    assert_eq!(insertion.before, vec![1020.0]);
    assert_eq!(insertion.delayed(0), 1440.0 + 480.0, "pushed past the 18:00 closing to 08:00 next day");
}

/// `E[min(d, max(0, d - M))] / d` for `M` normal of mean `mu` and deviation `sigma`, by Simpson's
/// rule over `mu` +- 12 `sigma`.
fn integral(d: f64, mu: f64, sigma: f64) -> f64 {
    let n = 20_000;
    let (a, h) = (mu - 12.0 * sigma, 24.0 * sigma / n as f64);
    let f = |m: f64| (d - m).clamp(0.0, d) * density((m - mu) / sigma) / sigma;
    let inner: f64 = (1..n).map(|i| f(a + i as f64 * h) * if i % 2 == 1 { 4.0 } else { 2.0 }).sum();
    (f(a) + inner + f(a + n as f64 * h)) * h / 3.0 / d
}

/// The reach in closed form against the integral it stands for, over margins below, inside and
/// beyond the delay and narrow to wide spreads; and with no spread, the rise at the mean margin.
#[test]
fn the_reach_is_the_expected_share_of_the_delay_that_raises_the_bound() {
    for (d, mu, sigma) in [(10.0, 0.0, 5.0), (10.0, 5.0, 2.0), (10.0, -8.0, 3.0), (10.0, 30.0, 10.0), (3.0, 1.0, 20.0), (60.0, 45.0, 0.5)] {
        let (closed, numeric) = (reach(d, mu, sigma), integral(d, mu, sigma));
        assert!((closed - numeric).abs() < 1e-5, "d {d}, mu {mu}, sigma {sigma}: {closed} against {numeric}");
    }
    assert_eq!((reach(10.0, 4.0, 0.0), reach(10.0, -3.0, 0.0), reach(10.0, 12.0, 0.0)), (0.6, 1.0, 0.0));
    assert!((normal(1.0) - 0.841_344_746).abs() < 1e-7 && (normal(-2.0) - 0.022_750_132).abs() < 1e-7);
}

/// Five joins of keys 1 to 5 over 100 minutes on two instruments: entries that outrank key 3.5
/// arrive at 3 / (100 x 2) per minute per instrument; none outranks key 1.
#[test]
fn the_overtaking_rate_counts_the_joins_of_smaller_key() {
    let rates = Rates::new(vec![5.0, 1.0, 4.0, 2.0, 3.0], 0.0, 100.0, 2);
    assert_eq!((rates.rate(3.5), rates.rate(1.0), rates.rate(9.0)), (0.015, 0.0, 0.025));
}

/// The window runs from the session's opening until it holds 256 joins, then from its oldest.
#[test]
fn the_window_starts_at_its_oldest_join_once_full() {
    let mut log: VecDeque<Joined> = (0..WINDOW - 1).map(|i| Joined { at: 50.0 + i as f64, remaining: vec![] }).collect();
    assert_eq!(window_start(&log, 7.0), 7.0);
    log.push_back(Joined { at: 900.0, remaining: vec![] });
    assert_eq!(window_start(&log, 7.0), 50.0);
}

/// A step's tail is the longest chain of planned minutes after it.
#[test]
fn a_tail_is_the_longest_chain_after_a_step() {
    use crate::graph::STORAGE_TRAITS;
    use crate::paths::plan::{Plan, PlanStep};
    let step = |deps: &[u16], minutes| PlanStep { class: STORAGE_TRAITS, plates: vec![0], deps: deps.to_vec(), minutes, declared: true, own_time: false, max_wait: None, spread: None, instrument_type: None, window: Default::default() };
    let plan = Plan { steps: vec![step(&[], 5.0), step(&[0], 10.0), step(&[0], 3.0), step(&[1, 2], 7.0)], plates: vec![] };
    assert_eq!(tails(&plan), vec![17.0, 7.0, 7.0, 0.0]);
}
