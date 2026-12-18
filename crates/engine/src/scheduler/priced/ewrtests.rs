//! ewr's insertion cost on hand-built queues: over `K_e`, it is the rise in `sum w_x C_x`
//! (`w_x = 1 / K_x`) that inserting the entry causes, when the queue is served in prw's order
//! (least key first, a queued entry before the inserted one at an equal key) and nothing further
//! arrives. The serving below is a plain simulation of that queue, independent of the formula.

use super::ewr::insertion;

/// Each completion when `queue` (`(key, minutes)`, in join order) and `extra` (`(key, minutes,
/// arrival)`, last) are served one at a time from `free`, least key first among those present.
fn completions(queue: &[(f64, f64)], extra: Option<(f64, f64, f64)>, free: f64) -> Vec<f64> {
    let mut items: Vec<(f64, f64, f64)> = queue.iter().map(|&(k, m)| (k, m, f64::NEG_INFINITY)).collect();
    items.extend(extra);
    let (mut done, mut t) = (vec![f64::NAN; items.len()], free);
    while done.iter().any(|d| d.is_nan()) {
        let waiting = (0..items.len()).filter(|&i| done[i].is_nan());
        let present: Vec<usize> = waiting.clone().filter(|&i| items[i].2 <= t).collect();
        let Some(&next) = present.iter().min_by(|&&a, &&b| items[a].0.total_cmp(&items[b].0).then(a.cmp(&b))) else {
            t = waiting.map(|i| items[i].2).fold(f64::INFINITY, f64::min);
            continue;
        };
        t += items[next].1;
        done[next] = t;
    }
    done
}

/// `sum C_x / K_x` over the served items.
fn weighted(keys: &[f64], done: &[f64]) -> f64 {
    keys.iter().zip(done).map(|(k, c)| c / k).sum()
}

/// The rise in `sum w_x C_x` from inserting `(mine, minutes)` arriving at `arrive`.
fn rise(queue: &[(f64, f64)], free: f64, arrive: f64, (mine, minutes): (f64, f64)) -> f64 {
    let keys: Vec<f64> = queue.iter().map(|q| q.0).collect();
    let before = weighted(&keys, &completions(queue, None, free));
    let with = completions(queue, Some((mine, minutes, arrive)), free);
    weighted(&[keys, vec![mine]].concat(), &with) - before
}

/// By hand: free at 10, the entry (key 4, 6 min) there at once. Ahead: the key-2 and key-4 entries
/// (5 + 3 minutes), so it starts at 18 and finishes at 24; it precedes the key-8 and key-16
/// entries, each 6 minutes later. Cost 18 + 6 + 6 x (4/8 + 4/16) = 28.5; over 4, 7.125 = 24/4 +
/// 6/8 + 6/16, the rise in the weighted sum.
#[test]
fn the_cost_over_the_key_is_the_rise_in_the_weighted_sum() {
    let queue = [(8.0, 7.0), (2.0, 5.0), (16.0, 2.0), (4.0, 3.0)];
    let got = insertion(&[(2.0, 5.0), (4.0, 3.0), (8.0, 7.0), (16.0, 2.0)], 10.0, 10.0, (4.0, 6.0));
    assert_eq!((got.start, got.cost), (18.0, 28.5));
    assert!((rise(&queue, 10.0, 10.0, (4.0, 6.0)) - got.cost / 4.0).abs() < 1e-12);
}

/// An entry that arrives late is passed by larger-key entries that start before it is there, and
/// delays only the rest: arriving at 25 with the same queue, the key-8 entry starts at 18 and ends
/// at 25, so the entry starts at 25 and delays only the key-16 one. Across queues and arrivals the
/// identity holds whatever the arrival.
#[test]
fn the_identity_holds_when_larger_keys_start_before_the_entry_arrives() {
    let sorted = [(2.0, 5.0), (4.0, 3.0), (8.0, 7.0), (16.0, 2.0)];
    let late = insertion(&sorted, 10.0, 25.0, (4.0, 6.0));
    assert_eq!((late.start, late.cost), (25.0, 25.0 + 6.0 + 6.0 * 4.0 / 16.0));
    for arrive in [0.0, 12.0, 18.0, 19.5, 25.0, 27.0, 40.0] {
        for mine in [1.0, 2.0, 3.0, 8.0, 20.0] {
            let cost = insertion(&sorted, 10.0, arrive, (mine, 6.0)).cost;
            assert!((rise(&sorted, 10.0, arrive, (mine, 6.0)) - cost / mine).abs() < 1e-9, "arrive {arrive}, key {mine}");
        }
    }
}

/// Equal keys and equal minutes: the cost is the start after all the work there plus the entry's
/// own minutes, whatever the order (nothing is overtaken).
#[test]
fn with_equal_keys_the_cost_is_the_work_there() {
    let queue = [(5.0, 4.0); 3];
    let got = insertion(&queue, 7.0, 0.0, (5.0, 4.0));
    assert_eq!(got.cost, 7.0 + 12.0 + 4.0);
}
