//! The rules' own random stream (rebuild slice 1, audit P14).
//!
//! A rule that draws at random (`random`'s instrument pick, `lottery`'s draws) used to draw
//! either from the experiment's WALK rng, which the walk also draws step durations and trash
//! from, so choosing the rule changed the workload; or, for lottery, from a constant seed that
//! ignored `--seed`. Now the event core owns ONE [`sched_rng`] per run (`engine::core::state`),
//! seeded from the run seed XOR [`SCHED_SEED_SALT`] and handed to the rule's `route`, `pick` and
//! `admit` as their `rng`, following the salts in `streams.rs`: the rule's draws follow `--seed`
//! and touch no other stream. (Rebuild slice 12 deleted `RunRng`, the reseedable cell the old
//! trait kept inside each rule; nothing used it once every rule was native.)

use rand::SeedableRng;
use rand::rngs::StdRng;

/// "SCHED". Owned by the rules' draws and no other stream.
pub const SCHED_SEED_SALT: u64 = 0x53_43_48_45_44;

/// The rules' stream for run `seed`.
pub fn sched_rng(seed: u64) -> StdRng {
    StdRng::seed_from_u64(seed ^ SCHED_SEED_SALT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::RngCore;

    /// The stream follows the run seed: the same seed replays, another seed draws differently.
    #[test]
    fn the_stream_follows_the_run_seed() {
        let first = sched_rng(7).next_u64();
        assert_ne!(sched_rng(8).next_u64(), first, "a different seed draws differently");
        assert_eq!(sched_rng(7).next_u64(), first, "the same seed replays");
    }

    /// Salted: the rules' stream is not the plain `seed_from_u64(seed)` stream.
    #[test]
    fn the_stream_is_salted() {
        assert_ne!(sched_rng(42).next_u64(), StdRng::seed_from_u64(42).next_u64());
    }
}
