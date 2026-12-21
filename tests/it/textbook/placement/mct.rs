//! mct, Minimum Completion Time in immediate mode: Armstrong, Hensgen & Kidd 1998 (SmartNet);
//! Braun et al. 2001, "A comparison of eleven static heuristics for mapping a class of
//! independent tasks onto heterogeneous distributed computing systems", JPDC 61(6). Tasks
//! are taken in arrival order and each goes to the machine minimising its completion time
//! CT(t, m) = ready(m) + ETC(t, m), where ETC is THAT machine's execution time. In the lab:
//! a step goes to the instrument minimising `max(instrument free, step ready + transit from
//! the plate's current instrument) + that instrument's own duration`. Queue order is arrival
//! order (the textbook rule reorders nothing), so these tests assert only instrument choice.
//!
//! Today (audit): CT = absolute free_at + transit from whichever same-class instrument ANY
//! experiment picked last + a per-class constant that cancels, i.e. Braun's OLB with a
//! stickiness term. No instrument's own time is read.

use super::slow_fast;
use crate::harness::{chain, file, run, run_with, SEED};

/// Braun et al.: CT includes the machine's own ETC, so between two idle machines the faster
/// one wins, whatever order they are listed in.
///
/// Scenario: one experiment, one `liquid` step with NO declared duration, both handlers idle.
/// By hand: the plate leaves the store at 4 and reaches either handler at 5 (1 min transit);
/// CT(Fast) = 5 + 10 = 15, CT(Slow) = 5 + 100 = 105, so FastLiquid in BOTH file orders.
/// Today: SlowLiquid [5, 105] when it is listed first (it picks by id), FastLiquid otherwise.
#[test]
fn mct_sends_a_step_to_the_faster_idle_instrument_in_either_file_order() {
    for slow_first in [false, true] {
        let r = run("mct", &slow_fast(slow_first), &file(vec![chain(0.0, &[("Multi/Short", 0.0)])]));
        let step = &r.of(0)[1];
        assert_eq!(step.start, 5.0, "precondition: both handlers idle, the plate arrives at 5");
        let chose = step.instrument.as_deref().unwrap_or_default();
        assert_eq!(chose, "FastLiquid", "MCT (Braun 2001): min completion time = ready + own ETC; slow listed first: {slow_first}");
    }
}

/// Braun et al.: MCT, unlike OLB, waits for a busy machine when it still finishes sooner.
///
/// Scenario (FastLiquid listed first): exp 0 at t=0 declares a 40-min liquid step; both
/// handlers are idle and equal for it, so it lands on FastLiquid [5, 45] (precondition).
/// Exp 1 at t=1 has a liquid step with no declared duration; it leaves the store at 8 and
/// reaches a handler at 9. By hand: CT(Fast) = max(45, 9) + 10 = 55; CT(Slow) = 9 + 100 =
/// 109. MCT queues it on FastLiquid, finishing at 55. Today: SlowLiquid [9, 109], because
/// SlowLiquid's free-at (0) is earlier — Braun's OLB, not MCT.
#[test]
fn mct_waits_for_a_busy_fast_instrument_when_it_still_finishes_sooner() {
    let e = file(vec![chain(0.0, &[("Multi/Short", 40.0)]), chain(1.0, &[("Multi/Short", 0.0)])]);
    let r = run_with("mct", &slow_fast(false), &e, SEED, |p, _| p.storage_capacity = 100);
    let first = &r.of(0)[1];
    assert_eq!((first.instrument.as_deref(), first.start, first.end), (Some("FastLiquid"), 5.0, 45.0), "precondition");
    let step = &r.of(1)[1];
    assert_eq!(step.arrive, 9.0, "precondition: exp 1 reaches a handler at 9");
    let chose = step.instrument.as_deref().unwrap_or_default();
    assert_eq!(chose, "FastLiquid", "MCT: CT(Fast) = 45 + 10 = 55 beats CT(Slow) = 9 + 100 = 109");
    assert_eq!(step.end, 55.0, "MCT: exp 1's step completes at its minimum completion time, 55");
}

/// LiqA alone on bench A; the store, LiqB (also 10 min) and the imager on bench B. 1 min
/// within a bench, 50 between. From the audit's `mctlab.toml`, with instrument-own times.
const TRANSIT_LAB: &str = r#"
[lab]
name = "near and far"
[transit]
within_bench = 1.0
between_benches = 50.0
[[bench]]
name = "A"
instruments = [ { name = "LiqA", capacity = "multi", duration = "short", processing_time = 10.0 } ]
[[bench]]
name = "B"
instruments = [
  { name = "Store",  capacity = "storage", processing_time = 2.0 },
  { name = "LiqB",   capacity = "multi",  duration = "short", processing_time = 10.0 },
  { name = "Imager", capacity = "single", duration = "long",  processing_time = 1.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// MCT's ready time is when the task could START on the machine, which in the lab includes
/// the plate's trip from where it is (the docs: "the only scheduler that prices the journey").
///
/// Scenario: four one-step experiments at t = 0, 200, 400, 600, far enough apart that both
/// handlers are idle at every decision (precondition). The plate is at the store on bench B.
/// By hand: CT(LiqB) = ready + 1 + 10, CT(LiqA) = ready + 50 + 10, so every step goes to LiqB.
/// Today: LiqA, LiqB, LiqA, LiqB — it prices transit from the last pick, not from the plate.
#[test]
fn mct_prices_the_trip_from_where_the_plate_is() {
    let e = file([0.0, 200.0, 400.0, 600.0].iter().map(|&t| chain(t, &[("Multi/Short", 0.0)])).collect());
    let r = run("mct", TRANSIT_LAB, &e);
    for x in 0..4 {
        assert!(r.finish(x) < 200.0 * (x + 1) as f64, "precondition: exp {x} is done before the next arrives");
    }
    let chose: Vec<String> = (0..4).map(|x| r.path(x)[1].clone()).collect();
    assert_eq!(chose, ["LiqB"; 4], "MCT: CT includes the trip from the plate's store on bench B (1 min) vs LiqA (50 min)");
}
