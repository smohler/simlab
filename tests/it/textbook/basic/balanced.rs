//! balanced: Least-Work-Left routing. Source: Harchol-Balter, Performance Modeling and
//! Design of Computer Systems (2013), ch. 24, "Task assignment policies"; Winston (1977).
//! Each job goes to the server whose unfinished work is smallest: the remaining minutes of
//! the step in progress plus the steps queued there. Reservations for plates that have not
//! arrived are not work.

use super::{gap_probe, lab, two};
use crate::harness::{chain, file, run};

const RULE: &str = "balanced";

/// **Property (LWL, Harchol-Balter 2013 ch. 24):** a step joins the instrument with the
/// least work present. A plate that is still elsewhere is not work.
///
/// **Scenario:** [`two`] with [`gap_probe`]: E0 at 0 incubates 450; E1 at 0 spends 395 on
/// the Liquid handler and then incubates 600; E2 at 20 incubates 50.
///
/// **By hand:** E0 reaches an incubator at 3 (both empty) and holds it 3-453. E1 is on the
/// Liquid until about 400. E2 reaches the incubators at 23. Work present: E0's incubator
/// 430 min, the other 0. So E2 joins the other one and runs 23-73. This holds whichever
/// incubator E0 took, and whether or not the step's own 50 min are counted (480 vs 50).
///
/// **Today:** E2 joins Inc1 behind E0 and starts at 453 (a 430-min wait). Inc2's horizon
/// at 23 already held bookings made ahead for E0's measurement (453) and E1's incubation
/// (458-1058), and neither plate was there.
///
/// **Assumes:** Q1. The assertion is on E2's incubation, not on measurements.
#[test]
fn balanced_joins_the_incubator_with_no_work_present() {
    let r = run(RULE, &two(), &gap_probe());
    let e0 = r.of(0)[1];
    let e2 = r.of(2)[1];
    assert_eq!((e0.start, e0.end, e2.arrive), (3.0, 453.0, 23.0), "precondition: E0 incubates 3-453, E2 reaches the incubators at 23");
    let other = if e0.instrument.as_deref() == Some("Inc1") { "Inc2" } else { "Inc1" };
    assert!(!r.rows.iter().any(|w| w.experiment_id != 2 && w.instrument.as_deref() == Some(other) && w.arrive <= 23.0 && 23.0 < w.end), "precondition: at 23 no plate is at {other}");
    assert_eq!((e2.instrument.as_deref(), e2.start), (Some(other), 23.0), "LWL: E2 joins {other} (0 min of work) at once, not E0's incubator (430 min)");
}

/// Slow (100 min) and Fast (10 min) incubators, in the given file order.
fn slow_fast(slow_first: bool) -> String {
    let (slow, fast) = (("Slow", "single", "long", 100.0), ("Fast", "single", "long", 10.0));
    let store = ("Store", "single", "short", 1.0);
    if slow_first { lab(&[store, slow, fast]) } else { lab(&[store, fast, slow]) }
}

/// **Property (LWL on heterogeneous servers, Harchol-Balter 2013 ch. 24):** work is
/// measured in each instrument's own minutes, so the work a step adds to a candidate is its
/// duration THERE. With both incubators empty, the fast one is left with less work.
///
/// **Scenario:** `slow_fast`: Slow (processing_time 100) and Fast (10), both empty, in
/// both file orders. One experiment with one undeclared incubate step, so the
/// instrument's own time decides its length.
///
/// **By hand:** the work left after joining is 0 + 100 on Slow and 0 + 10 on Fast, so the
/// step goes to Fast and runs 3-13. The same holds in both file orders.
///
/// **Today:** with Slow listed first it goes to Slow (3-103). Both horizons are 0 and the
/// tie goes to the first instrument in the lab file (audit S6: finish 114 vs 24).
///
/// **Assumes:** the step's own minutes on each candidate count as work. The user's note that
/// balanced differs from FIFO on heterogeneous speeds implies this. Under LWL without them
/// both empty incubators tie, so confidence is medium. Measurement (random today, P9)
/// comes after the asserted step.
#[test]
fn balanced_sends_a_step_to_the_fast_incubator_when_both_are_empty() {
    for slow_first in [true, false] {
        let r = run(RULE, &slow_fast(slow_first), &file(vec![chain(0.0, &[("incubate", 0.0)])]));
        let step = r.of(0)[1];
        let own = if step.instrument.as_deref() == Some("Slow") { 100.0 } else { 10.0 };
        assert_eq!((step.start, step.end - step.start), (3.0, own), "precondition: the undeclared step starts at 3 and takes its instrument's own time");
        assert_eq!(step.instrument.as_deref(), Some("Fast"), "LWL (slow listed first: {slow_first}): the step adds 10 min to Fast and 100 to Slow");
    }
}
