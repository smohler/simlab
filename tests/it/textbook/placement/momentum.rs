//! momentum: a simlab heuristic, no published algorithm (CHECKLIST.md: "project-specific";
//! momentum.rs cites a "restaurant observation"). Nearest literature: adaptive load sharing
//! whose policy changes with system load (Eager, Lazowska & Zahorjan, IEEE TSE 12(5), 1986;
//! Shivaratri, Krueger & Singhal, IEEE Computer 25(12), 1992). Own spec (momentum.rs,
//! priority.ts): track system-wide load over a window; RISING load -> spread work, avoid hot
//! nodes and benches (like benchaware); FALLING load -> concentrate on clearing nodes; flat
//! -> a blend. It is placement only.
//!
//! Reading taken, in MINUTES: system load = outstanding minutes of work in the lab at the
//! decision; its trend is taken over a window of TIME; a hot bench is one with more
//! outstanding minutes per instrument. "Concentrate" is vague in the spec (the audit's
//! skeptic notes argmin-free-at already is "stack on the node that clears soonest"), so no
//! test here pins what the falling branch does beyond not paying for spreading.
//!
//! Today (audit): load = sum of ABSOLUTE free-at timestamps, which never decreases, over a
//! window of 20 calls; bench load = an unnormalised sum of timestamps. So an idle lab reads
//! as rising load, and a bench reads as hot for having two instruments.

use super::{burst, split, SPLIT_LAB};
use crate::harness::{chain, file, run_with, SEED};

/// Spec, rising branch: under a rising burst, spread work away from hot benches, measured
/// per instrument.
///
/// Scenario: 30 identical one-step 60-min plates at t=0 (load rises from 0 to ~1800 min);
/// LA1 and LA2 on bench A, LB on bench B. By hand, spreading by outstanding minutes per
/// instrument gives 10 / 10 / 10 (see benchaware's identical scenario): no instrument carries
/// more than its share. Today: 10 / 9 / 11 — plate 28 queues on LB from 610 while LA1 has
/// been free since 544, because bench A's summed timestamps count two instruments.
#[test]
fn momentum_spreads_a_rising_burst_evenly_per_instrument() {
    let r = burst("momentum");
    let s = split(&r);
    assert_eq!(s.iter().sum::<usize>(), 30, "precondition: every plate ran its step on one of the three");
    assert_eq!(s, [10, 10, 10], "momentum spec (rising -> spread, like benchaware): equal minutes per instrument");
}

/// Spec: an idle lab carries no load, so it cannot read as RISING load, and no bench is hot.
///
/// Scenario: [`SPLIT_LAB`] with 20 min between benches; three plates at t=0 (100, 110 and
/// 80 min, declared) land on LA1, LA2 and LB, then the lab stands idle; a probe plate (60 min,
/// the instrument's own time) arrives at t=1000, and at t=10000 in a second run
/// (precondition: every earlier visit ended ~800+ min before). By hand: outstanding work is
/// 0 everywhere, so whether the trend reads falling or flat, nothing justifies spreading;
/// the plate is in the hotel on bench A and starts on LA1 or LA2 1 min after leaving it, but
/// on LB only after a 20-min trip. So it runs on bench A. Today: LB in both runs. LB is not
/// the earliest-free instrument (fcfs takes LA1 here); the rising branch fired on a lab idle
/// for up to ~9800 min and read bench A as hot for its two instruments' summed timestamps.
#[test]
fn momentum_does_not_read_an_idle_lab_as_rising_load() {
    let lab = SPLIT_LAB.replace("between_benches = 1.0", "between_benches = 20.0");
    for probe in [1000.0, 10000.0] {
        let mut e: Vec<_> = [100.0, 110.0, 80.0].iter().map(|&d| chain(0.0, &[("liquidslow", d)])).collect();
        e.push(chain(probe, &[("liquidslow", 0.0)]));
        let r = run_with("momentum", &lab, &file(e), SEED, |p, _| p.storage_capacity = 100);
        let last = (0..3).map(|x| r.finish(x)).fold(0.0, f64::max);
        assert!(last < probe - 800.0, "precondition: the lab has been idle for ~800+ min when the probe arrives");
        let chose = r.path(3)[1].clone();
        assert!(chose.starts_with("LA"), "momentum spec: an idle lab has no hot bench and no rising load; probe at {probe} went to {chose}");
    }
}

