//! The PRIORITY stream, on its own salted rng.
//!
//! S-151. Priority was drawn inside `demand::event_at`, interleaved with samples and steps on
//! the shared rng — and `sample_priority` consumes a draw only when the range is non-empty.
//! So turning priority on shifted every later complexity draw, which made two runs that differ
//! ONLY in `priority_max` incomparable. That is fatal once selecting a scheduler enables the
//! stream it ranks on: the same seed has to mean the same facility load.

use crate::demand::{DemandEvent, sample_priority};
use crate::parameters::Parameters;
use rand::SeedableRng;

/// Salt for the priority rng, so the complexity draws stay byte-identical whatever the
/// priority range is.
const PRIORITY_SEED_SALT: u64 = 0x50_52_49_4F_00; // "PRIO"

/// Draw a priority per APERIODIC event. A range of width zero assigns nothing and touches no
/// rng, which is what keeps the default (`0..=0`) baseline identical to the in-line draw this
/// replaces. Recurring events (`period.is_some()`) are skipped: `streams::periodic_event`
/// already draws theirs from the periodic salt, which is decoupled from complexity too.
pub(crate) fn assign_priorities(events: &mut [DemandEvent], params: &Parameters, seed: u64) {
    let (lo, hi) = (params.priority_min, params.priority_max);
    if hi <= lo {
        return;
    }
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed ^ PRIORITY_SEED_SALT);
    for e in events.iter_mut().filter(|e| e.period.is_none()) {
        e.priority = Some(sample_priority(lo, hi, &mut rng));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(max: u8) -> Parameters {
        Parameters { total_experiments: 40, priority_max: max, ..Default::default() }
    }

    /// The reason the stream was moved: complexity must not move when priority does.
    #[test]
    fn widening_the_priority_range_leaves_every_complexity_draw_untouched() {
        let (off, on) = (crate::demand::generate(&params(0), 7), crate::demand::generate(&params(9), 7));
        assert_eq!(off.len(), on.len());
        for (a, b) in off.iter().zip(&on) {
            assert_eq!((a.time, a.samples, a.steps), (b.time, b.samples, b.steps), "exp {}", a.experiment_id);
        }
    }

    #[test]
    fn a_range_of_width_zero_assigns_the_floor_and_a_wide_one_varies() {
        let mut events = crate::demand::generate(&params(0), 7);
        assign_priorities(&mut events, &params(0), 7);
        assert!(events.iter().all(|e| e.priority.is_none()));
        assign_priorities(&mut events, &params(9), 7);
        let distinct: std::collections::BTreeSet<Option<u8>> = events.iter().map(|e| e.priority).collect();
        assert!(distinct.len() > 1, "a 0..=9 range assigned one value: {distinct:?}");
    }

    /// A salt is only a salt if it produces a different sequence from the shared rng.
    #[test]
    fn the_priority_salt_is_independent_of_the_complexity_rng() {
        let events = crate::demand::generate(&params(9), 7);
        let shared: Vec<u8> = {
            let mut rng = rand::rngs::StdRng::seed_from_u64(7);
            (0..events.len()).map(|_| sample_priority(0, 9, &mut rng)).collect()
        };
        let drawn: Vec<u8> = events.iter().map(|e| e.priority.expect("a 0..=9 range assigns every aperiodic event")).collect();
        assert_ne!(drawn, shared, "the priority stream reused the seed unsalted");
    }
}
