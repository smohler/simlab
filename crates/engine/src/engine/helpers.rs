// What the old walk's loop used (`print_progress`, `prune_history`, `ExperimentContext`,
// `spawn_job`/`step_job`/`finish_job`, `total_slots`) went with it in rebuild slice 5b. What is
// left: the per-experiment seed and
// `build_outcome`, which the event core's record closes every experiment with.
use crate::demand::DemandEvent;
use crate::paths;
use super::types::Outcome;

/// "WALK", the salt this stream family owns, following `streams.rs`.
const WALK_SEED_SALT: u64 = 0x57_41_4C_4B_00;
/// 2^64 / phi. Scatters adjacent ids across the whole range before mixing.
const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// The rng stream one experiment walks on. Public because it is a CONTRACT, not an
/// implementation detail: the walk's draws must be a function of `(seed, experiment_id)`
/// and nothing else, or a concurrent walk stops being reproducible.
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

pub(super) fn build_outcome(event: &DemandEvent, arrival: f64, path: paths::ExperimentPath, copy: Option<u16>) -> Outcome {
    let finish = arrival + path.total_time;
    let backlog_time = (arrival - event.time).max(0.0);
    let priority = path.priority;
    Outcome {
        path,
        requested: event.time,
        arrival,
        finish,
        backlog_time,
        priority,
        entry: event.entry.as_ref().map(|e| e.index),
        copy,
    }
}
