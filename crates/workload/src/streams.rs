//! The independent demand label streams. Each draws a label from its OWN salted
//! rng so the complexity/priority draws in `demand` stay byte-identical: a
//! deadline, a ticket count and a recurrence period, each decoupled from
//! `samples × steps`. They are labels the schedulers read; none changes how long
//! any instrument takes. The service-time stream is deleted (rebuild slice 7b): sjf, srtf, lrtf,
//! hrrn and ljf rank on the experiment's real planned work (`paths::work`).
//!
//! Extracted from `demand.rs` (C7): that file was 358 LOC against the 250 limit. The recurring
//! streams (task ids, per-stream periods) moved to `periodic.rs` in rebuild slice 7a, behavior
//! preserved; `assign_deadlines` stays here and now gives a task's jobs one relative deadline.

use crate::demand::DemandEvent;
use crate::parameters::Parameters;
use rand::Rng;
use rand::SeedableRng;

/// Salt mixed into the seed for the deadline rng so its stream is independent
/// of the complexity/priority draws (which must stay byte-identical).
const DEADLINE_SEED_SALT: u64 = 0x51_4D_44_4C_00; // "QMDL"

/// Salt for the ticket-share rng so the proportional-share draw never perturbs
/// the complexity/priority/deadline streams — baseline stays byte-identical.
const TICKET_SEED_SALT: u64 = 0x54_4B_54_53_00; // "TKTS"

/// Draw an independent proportional SHARE (lottery tickets) per event from a
/// SEPARATE salted rng stream, so the complexity/priority/deadline draws stay
/// byte-identical. The share carries no dependence on samples/steps — it is an
/// entitlement ("owed 3x the attention"), not a work estimate. Off (every share
/// left `None`) unless `ticket_max` exceeds `ticket_min`; a rule that needs shares then gives each
/// experiment one ticket and says so (`Results.inputs`), or has them drawn when it is selected.
pub(crate) fn assign_tickets(events: &mut [DemandEvent], params: &Parameters, seed: u64) {
    let (lo, hi) = (params.ticket_min, params.ticket_max);
    if hi <= lo {
        return;
    }
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed ^ TICKET_SEED_SALT);
    for e in events.iter_mut() {
        e.tickets = Some(rng.r#gen_range(lo as u64..hi as u64) as usize);
    }
}

/// Draw an independent absolute deadline per event from a SEPARATE rng stream
/// (salted seed) so the complexity/priority draws above stay byte-identical —
/// baseline finish vectors are preserved. Slack is uniform over the window and
/// carries no dependence on samples/steps.
///
/// A recurring TASK's jobs share ONE relative deadline D (rebuild slice 7a): the first job of a
/// task draws it, the rest reuse it, and it is clamped to the task's period T (a job due after
/// its successor is released is not a periodic-task deadline). dms ranks on that D.
pub(crate) fn assign_deadlines(events: &mut [DemandEvent], params: &Parameters, seed: u64) {
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed ^ DEADLINE_SEED_SALT);
    let (lo, hi) = (params.deadline_slack_min, params.deadline_slack_max);
    let mut per_task: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
    for e in events.iter_mut() {
        let drawn = |rng: &mut rand::rngs::StdRng| if lo >= hi { lo } else { rng.r#gen_range(lo..hi) };
        let slack = match (&e.task, e.period) {
            (Some(task), Some(period)) => *per_task.entry(task.clone()).or_insert_with(|| drawn(&mut rng).min(period)),
            _ => drawn(&mut rng),
        };
        e.deadline = Some(e.time + slack);
    }
}

/// "WALK", the salt the per-experiment stream family owns.
const WALK_SEED_SALT: u64 = 0x57_41_4C_4B_00;
/// 2^64 / phi. Scatters adjacent ids across the whole range before mixing.
const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// The rng stream one experiment walks on. Public because it is a CONTRACT, not an
/// implementation detail: the walk's draws must be a function of `(seed, experiment_id)`
/// and nothing else, or a concurrent walk stops being reproducible. Moved here from
/// `engine::helpers` (behaviour-preserving) so the workload can name a week's measurement as
/// a run names it (`paths::plan::measured::name_week`); the engine re-exports it.
///
/// S-92 replaced `seed.wrapping_add(id)`, which made run `s` use streams `s..s+899` and
/// run `s+1` use `s+1..s+900` — 899 of 900 streams SHARED, one experiment out of step.
/// Measured tell: failure counts over seeds 1..=20 were 18, all twenty, sample variance
/// 0.0000 against a binomial 17.64. Shifting the seed shifted the window, and 98% of
/// experiments never fail, so the count could not move. Seeds 1000 apart, which do not
/// overlap, gave variance 36.47 on the same code.
///
/// splitmix64's finalizer, not `DefaultHasher`: its output is unspecified across Rust
/// versions, so it cannot back a recorded baseline.
pub fn experiment_seed(seed: u64, experiment_id: usize) -> u64 {
    let mut z = (seed ^ WALK_SEED_SALT).wrapping_add(GOLDEN.wrapping_mul(experiment_id as u64 + 1));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

// Tests are inline rather than in a `streams/tests.rs`: `src/` is at the
// 5-subfolder limit, so a new `streams/` directory would breach it.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::periodic::generate_periodic;

    fn events(n: usize) -> Vec<DemandEvent> {
        (0..n).map(|i| bare(i as f64 * 10.0, i)).collect()
    }

    fn bare(time: f64, id: usize) -> DemandEvent {
        DemandEvent { time, experiment_id: id, samples: 2, steps: 2, ..DemandEvent::default() }
    }

    /// Each stream is OFF by default: an unset range leaves every field `None`,
    /// which `Results.inputs` reports when a selected rule needs the label.
    #[test]
    fn an_unset_range_assigns_nothing() {
        let mut ev = events(4);
        let p = Parameters::default();
        assign_tickets(&mut ev, &p, 42);
        assert!(ev.iter().all(|e| e.tickets.is_none()), "ticket_max <= ticket_min");
    }

    /// With a range set, every event gets a share drawn from inside it.
    #[test]
    fn a_set_ticket_range_assigns_shares_within_it() {
        let mut ev = events(20);
        let p = Parameters { ticket_min: 5, ticket_max: 40, ..Parameters::default() };
        assign_tickets(&mut ev, &p, 42);
        for e in &ev {
            let t = e.tickets.expect("share assigned");
            assert!((5..40).contains(&t), "share {t} outside [5,40)");
        }
    }

    /// A deadline is its own arrival time plus slack, so it is ordered by arrival
    /// only when slack is fixed — this is the absolute-due-date contract.
    #[test]
    fn a_deadline_is_the_arrival_time_plus_slack() {
        let mut ev = events(5);
        let p = Parameters { deadline_slack_min: 30.0, deadline_slack_max: 30.0, ..Parameters::default() };
        assign_deadlines(&mut ev, &p, 42);
        for e in &ev {
            assert_eq!(e.deadline, Some(e.time + 30.0));
        }
    }

    /// A real slack RANGE spreads deadlines off the arrival order, which is what
    /// decouples EDF from FCFS.
    #[test]
    fn a_slack_range_puts_deadlines_inside_it() {
        let mut ev = events(20);
        let p = Parameters { deadline_slack_min: 10.0, deadline_slack_max: 90.0, ..Parameters::default() };
        assign_deadlines(&mut ev, &p, 42);
        for e in &ev {
            let slack = e.deadline.expect("assigned") - e.time;
            assert!((10.0..90.0).contains(&slack), "slack {slack} outside [10,90)");
        }
    }

    /// No periodic streams requested, or a non-positive period, yields nothing —
    /// the aperiodic pool is untouched.
    #[test]
    fn no_streams_or_no_period_generates_nothing() {
        let p = Parameters { periodic_experiments: 0, periodic_period: 240.0, ..Parameters::default() };
        assert!(generate_periodic(&p, 42).is_empty(), "zero streams");
        let q = Parameters { periodic_experiments: 3, periodic_period: 0.0, ..Parameters::default() };
        assert!(generate_periodic(&q, 42).is_empty(), "non-positive period");
    }

    /// Moved from `demand.rs` with the period stream (C7). Real independent
    /// recurrence period: two events with IDENTICAL complexity (samples/steps) can
    /// carry DIFFERENT periods — the input is decoupled from samples*steps, so rms
    /// can rank on it apart from ljf.
    #[test]
    fn period_field_is_independent_of_complexity() {
        let base = DemandEvent { period: Some(10.0), ..bare(0.0, 0) };
        let twin = DemandEvent { period: Some(500.0), experiment_id: 1, ..base.clone() };
        assert_eq!((base.samples, base.steps), (twin.samples, twin.steps), "same complexity");
        assert_ne!(base.period, twin.period, "period is an independent axis");
    }
}
