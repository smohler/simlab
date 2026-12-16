//! `--load` on entries that arrive at a fixed `submit_time` (no `count`): a week laid out by hand.
//! Scaling one keeps its minute. At a multiple m every timed entry appears floor(m) times at its
//! own `submit_time`, and the fraction keeps an evenly spaced subset of them, by submit time, also
//! at their own minutes; below 1, only that subset, and never none. The subset is picked the way
//! Bresenham's line steps (rank r is kept when floor((r+1)k/n) > floor(rk/n)), so nothing is drawn
//! and no random stream is read.

/// How many copies of each timed entry, in the order given, at `multiple`: `minutes` are their
/// submit times. The extras are round(fraction x n) of them, evenly spaced in submit-time order.
pub(super) fn copies(minutes: &[f64], multiple: f64) -> Vec<usize> {
    let n = minutes.len();
    let whole = multiple.floor() as usize;
    let extra = ((multiple - multiple.floor()) * n as f64).round() as usize;
    let k = if whole == 0 { extra.max(1).min(n) } else { extra.min(n) };
    let mut by_time: Vec<usize> = (0..n).collect();
    by_time.sort_by(|&a, &b| minutes[a].total_cmp(&minutes[b]));
    let mut out = vec![whole; n];
    for (rank, &i) in by_time.iter().enumerate() {
        out[i] += usize::from((rank + 1) * k / n > rank * k / n);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::copies;

    const SIX: [f64; 6] = [0.0, 100.0, 200.0, 300.0, 400.0, 500.0];

    /// Twice is every entry twice; once is every entry once.
    #[test]
    fn a_whole_multiple_repeats_every_entry() {
        assert_eq!(copies(&SIX, 2.0), [2; 6]);
        assert_eq!(copies(&SIX, 1.0), [1; 6]);
    }

    /// By hand, half of six is k = 3: rank r is kept when floor(3(r+1)/6) > floor(3r/6), so ranks
    /// 1, 3 and 5 (minutes 100, 300, 500), every other one. One and a half is each once and those
    /// three again; a quarter is round(1.5) = 2: ranks 2 and 5 (floor(2*3/6) = 1 > 0, 2 > 1).
    #[test]
    fn a_fraction_keeps_an_evenly_spaced_subset() {
        assert_eq!(copies(&SIX, 0.5), [0, 1, 0, 1, 0, 1]);
        assert_eq!(copies(&SIX, 1.5), [1, 2, 1, 2, 1, 2]);
        assert_eq!(copies(&SIX, 0.25), [0, 0, 1, 0, 0, 1]);
    }

    /// Ranked by submit time, not by place in the file: the same six, shuffled, keep the same minutes.
    #[test]
    fn the_subset_is_spaced_in_time() {
        let shuffled = [500.0, 0.0, 300.0, 100.0, 400.0, 200.0];
        let kept: Vec<f64> = shuffled.iter().zip(copies(&shuffled, 0.5)).filter(|(_, c)| *c == 1).map(|(t, _)| *t).collect();
        assert_eq!(kept, [500.0, 300.0, 100.0]);
    }

    /// A quarter of one rounds to none; one is kept, as a counted entry keeps at least one.
    #[test]
    fn below_one_never_keeps_none() {
        assert_eq!(copies(&[42.0], 0.25), [1]);
        assert_eq!(copies(&[], 0.5), Vec::<usize>::new());
    }
}
