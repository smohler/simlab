//! EDF, Earliest Deadline First (Liu & Layland, J.ACM 20(1), 1973; Buttazzo, *Hard Real-Time
//! Computing Systems*, ch. 3-4). At every scheduling point the READY job with the earliest
//! ABSOLUTE deadline runs. The non-preemptive variant (Jeffay, Stanat & Martel, RTSS 1991)
//! still settles every contention by earliest deadline, and among work-conserving
//! non-preemptive schedules it meets every deadline that any of them can. Lab adaptation
//! (the user's decision): an instrument is a processor, a step is the unit of work, and
//! preemption happens only between steps; a running step is never interrupted.
//!
//! Today edf orders storage ADMISSION by deadline and nothing else (audit P1): at an
//! instrument, whoever booked first in the engine's pass order wins, so a job that arrives
//! at an instrument's queue later is served later whatever its deadline (audit D1/D3).
//!
//! Shared scenario, on [`LAB`]: experiment 0 is a blocker, submitted at 0 with one 100-min
//! incubate, due 5000; it retrieves 0-4 and holds the Incubator 4.5-104.5. Experiment 1 is
//! submitted at 10 with one 100-min incubate, due 2000; it reaches the Incubator at 14.5.
//! Experiment 2 is submitted at 20 and is the urgent one. When the Incubator frees at 104.5,
//! three visits compete: 1 (due 2000, waiting since 14.5), 2 (waiting since its arrival),
//! and the blocker's own measurement (due 5000).

use super::{INC, LAB, blocker_frees, due, met, visit, waiting_at};
use crate::harness::{Run, chain, file, run};

/// The three experiments: experiment 2's one step is `urgent`, and it is due at `deadline`.
fn contest(urgent: (&str, f64), deadline: f64) -> Run {
    let f = file(vec![
        due(chain(0.0, &[("Single/Long", 100.0)]), 5000.0),
        due(chain(10.0, &[("Single/Long", 100.0)]), 2000.0),
        due(chain(20.0, &[urgent]), deadline),
    ]);
    run("edf", LAB, &f)
}

/// Preconditions shared by every test: the Incubator frees at 104.5 with experiments 1 and
/// 2 both waiting, and 1 arrived first, so arrival order (FIFO) would serve 1.
fn both_waiting_one_first(r: &Run) -> f64 {
    let t = blocker_frees(r);
    assert_eq!(t, 104.5, "precondition: the blocker frees the Incubator at 104.5");
    waiting_at(r, &[1, 2], t);
    assert!(visit(r, 1, INC, 0).arrive < visit(r, 2, INC, 0).arrive, "precondition: experiment 1 arrives first");
    t
}

/// EDF's dispatch rule, step by step. Experiment 2's step is a 10-min incubate, due 200; it
/// reaches the Incubator at 24.5 (retrieve 20-24, hop 0.5).
///
/// By hand, at 104.5: deadlines 200 (exp 2) < 2000 (exp 1) < 5000 (blocker's measurement),
/// so exp 2 incubates 104.5-114.5. Exp 1's incubate (2000) starts before the blocker's
/// measurement (5000): at 114.5 or, if exp 2's own measurement (200) is ready then, at 124.5.
///
/// Today: the blocker's measurement goes at 104.5 (it booked first), exp 1 at 114.5, exp 2
/// only after exp 1's 100 minutes and measurement.
#[test]
fn the_earliest_deadline_waiting_step_takes_the_freed_instrument() {
    let r = contest(("Single/Long", 10.0), 200.0);
    let t = both_waiting_one_first(&r);
    let (urgent, other, blocker_measure) = (visit(&r, 2, INC, 0).start, visit(&r, 1, INC, 0).start, visit(&r, 0, INC, 1).start);
    assert_eq!(urgent, t, "EDF: when the Incubator frees at {t} the earliest-deadline waiting step (exp 2, due 200) starts on it; it started at {urgent}");
    assert!(other < blocker_measure, "EDF: exp 1 (due 2000) goes before the blocker's measurement (due 5000); exp 1 at {other}, measurement at {blocker_measure}");
}

/// EDF meets every deadline of a feasible instance. Experiment 2's one step is a 5-min
/// spin step, so its only Incubator visit is its measurement: retrieve 20-24, Centrifuge
/// 24.5-29.5, at the Incubator from 30.0, due 200.
///
/// By hand (EDF at 104.5): exp 2 measures 104.5-114.5, returns 115-117: finish 117 <= 200.
/// Exp 1 incubates 114.5-214.5 and measures by 234.5, finish <= 237 <= 2000. The blocker
/// measures by 234.5, finish <= 237 <= 5000. All three met.
///
/// FIFO by arrival at the Incubator (exp 1 at 14.5, exp 2 at 30.0) gives exp 1 104.5-204.5,
/// so exp 2 finishes no earlier than 204.5 + 10 + 0.5 + 2 = 217 > 200: the instance
/// discriminates. Today exp 2 finishes 237, missing by 37.
#[test]
fn a_feasible_instance_meets_every_deadline() {
    let r = contest(("Multi/Short", 0.0), 200.0);
    both_waiting_one_first(&r);
    let missed: Vec<(usize, f64)> = [(0, 5000.0), (1, 2000.0), (2, 200.0)].into_iter().filter(|&(e, d)| !met(&r, e, d)).collect();
    let finishes: Vec<f64> = (0..3).map(|e| r.finish(e)).collect();
    assert!(missed.is_empty(), "EDF meets every deadline of a feasible instance; missed {missed:?} (experiment, deadline), finishes {finishes:?}");
}

/// A job's own deadline decides its place: the same experiment 2 (the spin step, so its
/// measurement is what competes) due at 200 or at 5050.
///
/// By hand: due 200 it measures first at 104.5 and finishes 117. Due 5050 it is last of the
/// three (2000 < 5000 < 5050): exp 1 104.5-204.5 and its measurement, the blocker's
/// measurement, then exp 2 no earlier than 224.5, finish about 237. Today it finishes 237
/// both ways: its deadline never reaches the instrument.
#[test]
fn a_jobs_own_deadline_decides_its_place_at_the_instrument() {
    let (tight, loose) = (contest(("Multi/Short", 0.0), 200.0), contest(("Multi/Short", 0.0), 5050.0));
    both_waiting_one_first(&tight);
    both_waiting_one_first(&loose);
    let (a, b) = (tight.finish(2), loose.finish(2));
    assert!(a < b, "EDF: due 200 the job must be served ahead of the due-2000 job and finish earlier than when due 5050; finished {a} (due 200) vs {b} (due 5050)");
}
