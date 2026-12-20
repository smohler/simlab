//! Hotels over many small labs (`swap.rs`'s, each instrument given a hotel of 1 to 3 slots, no
//! room, or a free queue, and an arm of 0 to 1 min), each under a generated week with failures
//! and a rule of its own: no run deadlocks, and the hotel invariant (no hotel holds more plates
//! than its slots), asserted inside the engine after every pass of every instant, holds
//! throughout.

use super::super::lab::{assert_sane, run_local};
use super::super::swap::small_lab;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

/// `text` with each instrument that has no room beside it given, at random, a hotel, no room,
/// or a free queue.
fn hotels(text: &str, rng: &mut StdRng) -> String {
    let parts: Vec<&str> = text.split(", stack = 0").collect();
    let mut out = parts[0].to_string();
    for part in &parts[1..] {
        let room = match rng.gen_range(0..5) {
            0 => ", stack = 0".to_string(),
            1 => String::new(),
            _ => format!(", hotel = {}, hotel_arm = {:.1}", rng.gen_range(1..=3), rng.gen_range(0.0..1.0)),
        };
        out += &room;
        out += part;
    }
    out
}

/// Every rule twice over small hotel labs: every run finishes every experiment. Hotels were
/// full, arms moved and swapped, and units held at full doors, so the bound was binding.
#[test]
fn small_labs_with_hotels_finish_every_run_and_never_overfill_a_hotel() {
    let names = simlab::scheduler::names();
    let mut seen = simlab::engine::HotelUse::default();
    for seed in 0..(2 * names.len() as u64) {
        let mut rng = StdRng::seed_from_u64(1000 + seed);
        let text = hotels(&small_lab(&mut rng), &mut rng);
        let manifest = lab_manifest::parse(&text).unwrap_or_else(|e| panic!("seed {seed}: {e}\n{text}"));
        let rule = names[seed as usize % names.len()];
        let mut p = simlab::parameters::Parameters { total_experiments: 30, samples_max: 3, steps_max: 4, fail_rate: 0.05, scheduler_type: rule.to_string(), ..crate::harness::round_the_clock() };
        // rms and dms rank recurring tasks, which a generated week has none of: they refuse it by name.
        let Ok((g, events)) = simlab::labweek::scenario(&manifest, &mut p, seed) else {
            assert!(matches!(rule, "rms" | "dms"), "seed {seed}: {rule} refused the week");
            continue;
        };
        let n = events.len();
        let r = run_local(simlab::scheduler::from_name(rule).as_ref(), (g, p, events));
        assert_sane(&r);
        assert_eq!(r.results.completed, n, "seed {seed}, {rule}:\n{text}");
        let h = r.results.carriers.as_ref().and_then(|c| c.hotels).unwrap_or_default();
        (seen.full_minutes, seen.arm_moves, seen.swaps) = (seen.full_minutes + h.full_minutes, seen.arm_moves + h.arm_moves, seen.swaps + h.swaps);
    }
    assert!(seen.full_minutes > 0.0 && seen.arm_moves > 0 && seen.swaps > 0, "{seen:?}");
}
