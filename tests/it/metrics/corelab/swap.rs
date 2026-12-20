//! The swap at a blocked door and the stack invariant (`engine/core/carry/swap.rs`), on
//! `carry.rs`'s lab, then over many small labs with no room beside any instrument.

use super::carry::{stacked, starts, week, ONE_ARM};
use super::lab::{assert_sane, run_local, scenario};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use simlab::scheduler::Fcfs;

/// One arm, Inc with no room beside it. E0 is at Inc 6-11 and stays inside until carried off;
/// the arm brings E1 at 12 and, Inc being neither free nor roomy, holds it at the door, while
/// E0's return waits for a unit and the only one is that arm. Without the swap nothing would
/// move again. The arm SWAPS at 12: E1 goes in and starts at once, E0 comes out on its way home.
/// Blocked 11-12 (E0) and 17-20 (E1, fetched from the Store).
#[test]
fn one_unit_and_one_instrument_with_no_room_swap_instead_of_waiting_for_ever() {
    let r = run_local(&Fcfs, scenario(&stacked(ONE_ARM, 0), week(2)));
    assert_sane(&r);
    assert_eq!(r.results.completed, 2);
    assert_eq!(starts(&r, "Inc"), [6.0, 12.0]);
    let c = r.results.carriers.as_ref().expect("carriers");
    assert_eq!((c.kinds[0].holding_minutes, c.kinds[0].moves, c.blocked_minutes), (0.0, 4, 4.0));
}

/// Five plates, two arms, one place beside Inc: at 21 both arms hold a plate at Inc's door while
/// E1 is finished inside. Each swap lets one through; every plate is served.
#[test]
fn two_units_holding_at_one_door_swap_in_turn() {
    let r = run_local(&Fcfs, scenario(&stacked("[[carrier]]\nname = \"Arm\"\nkind = \"robot\"\ncount = 2", 1), week(5)));
    assert_sane(&r);
    assert_eq!(r.results.completed, 5);
    assert!(r.results.carriers.as_ref().expect("carriers").kinds[0].holding_minutes > 0.0);
}

/// A small lab drawn from `rng`: one to three benches, each with a Store and one to two of each
/// processing class, every one with no room beside it (`stack = 0`); a chute on the first; an
/// arm or two per bench, and one or two people for the whole lab, on a shift or not.
pub fn small_lab(rng: &mut StdRng) -> String {
    let n = rng.gen_range(1..=3);
    let mut text = format!("[lab]\nname = \"tight\"\n[transit]\nwithin_bench = {:.1}\nbetween_benches = {:.1}\n", rng.gen_range(0.5..2.0), rng.gen_range(2.0..6.0));
    for b in 0..n {
        text += &format!("[[carrier]]\nname = \"Arm{b}\"\nkind = \"robot\"\ncount = {}\nbenches = [\"B{b}\"]\n", rng.gen_range(1..=2));
    }
    let shift = if rng.gen_bool(0.5) { "hours = \"06:00-22:00\"\n" } else { "" };
    text += &format!("[[carrier]]\nname = \"Tech\"\nkind = \"person\"\ncount = {}\n{shift}", rng.gen_range(1..=2));
    for b in 0..n {
        text += &bench(rng, b);
    }
    text
}

fn bench(rng: &mut StdRng, b: usize) -> String {
    let mut rows = vec![format!("{{ name = \"S{b}\", capacity = \"single\", duration = \"short\", processing_time = 1.0 }}")];
    for (capacity, duration) in [("single", "long"), ("multi", "short"), ("multi", "long")] {
        for k in 0..rng.gen_range(1..=2) {
            rows.push(format!("{{ name = \"{capacity}{duration}{b}{k}\", capacity = \"{capacity}\", duration = \"{duration}\", processing_time = {:.1}, stack = 0 }}", rng.gen_range(3.0..30.0)));
        }
    }
    if b == 0 {
        rows.push("{ name = \"Bin\", capacity = \"trash\" }".into());
    }
    format!("[[bench]]\nname = \"B{b}\"\ninstruments = [\n  {},\n]\n", rows.join(",\n  "))
}

/// Forty small labs with no room anywhere, each under a generated week with failures and a rule
/// of its own: every run finishes every experiment, and the stack invariant, asserted inside the
/// engine after every pass of every instant, holds throughout. Units did hold at full doors and
/// finished plates did block, so the cycle the swap breaks was there to close.
#[test]
fn small_labs_with_no_room_anywhere_finish_every_run() {
    let names = simlab::scheduler::names();
    let (mut holding, mut blocked) = (0.0, 0.0);
    for seed in 0..40u64 {
        let mut rng = StdRng::seed_from_u64(seed);
        let text = small_lab(&mut rng);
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
        let c = r.results.carriers.as_ref().expect("carriers");
        (holding, blocked) = (holding + c.kinds.iter().map(|k| k.holding_minutes).sum::<f64>(), blocked + c.blocked_minutes);
    }
    assert!(holding > 0.0 && blocked > 0.0, "holding {holding}, blocked {blocked}");
}
