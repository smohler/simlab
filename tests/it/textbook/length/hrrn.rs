//! hrrn: Highest Response Ratio Next (Brinch Hansen 1971), non-preemptive. Whenever the
//! server frees at time t, every arrived job gets R = (w + s) / s, with w its wait so far
//! at t and s its service time, and the largest R runs. The ratio is re-evaluated at every
//! decision instant: short jobs are favoured, but a long job's ratio grows while it waits,
//! so an OLD long job overtakes a YOUNG short one (Brinch Hansen, *Operating System
//! Principles*, 1973, sec. 4.3; Stallings, *Operating Systems*, sec. 9.2).
//!
//! Lab mapping: job = experiment, s = its declared step minutes, t = the simulated instant
//! `Inc` frees. Q6 is open, so the scenario is built so that both wait definitions (since
//! submission, or since reaching `Inc`, 4 min later) and every Q5 choice of s (the step
//! alone, or plus the 7 min of retrieval, measurement and return) give the same order.
//!
//! Today (audit, group `length`): the ratio is computed at admission only, on a
//! `service_time` label or the step-count proxy, at an "instant" that is the admission
//! clock or the latest queued arrival, never the free instant; on a file run it is FIFO.

use super::{assert_waiting, run, step, step_order};
use crate::harness::chain;

/// Neither oldest-first nor shortest-first: the ratio decides, re-evaluated per decision.
///
/// Scenario (the audit's worked example): blocker E0, 400 min, holds `Inc` 4-404. Then
/// X = E1 (150 min, submitted 204), Z = E2 (120 min, submitted 224), Y = E3 (90 min,
/// submitted 394); they reach `Inc` at 208, 228 and 398, all before it frees at 404.
///
/// By hand at t = 404 (wait since submission / since ready; s = step / step + 7):
/// - R(X) = (200+150)/150 = 2.33 / (196+150)/150 = 2.31 / (200+157)/157 = 2.27
/// - R(Z) = (180+120)/120 = 2.50 / (176+120)/120 = 2.47 / (180+127)/127 = 2.42
/// - R(Y) = (10+90)/90 = 1.11 / 1.07 / 1.10
///
/// Z runs. When Z ends near 525: R(X) = (321+150)/150 = 3.14 against R(Y) =
/// (131+90)/90 = 2.46 (every variant keeps X ahead by > 0.6), so the OLD long job X
/// overtakes the YOUNG short one Y. Step order after E0: Z, X, Y = [2, 1, 3]. (SJF would
/// give Y, Z, X; FCFS X, Z, Y.)
///
/// Today: FCFS, [1, 2, 3].
#[test]
fn the_highest_response_ratio_runs_at_each_free_instant() {
    let jobs = vec![
        chain(0.0, &[("Single/Long", 400.0)]),
        chain(204.0, &[("Single/Long", 150.0)]),
        chain(224.0, &[("Single/Long", 120.0)]),
        chain(394.0, &[("Single/Long", 90.0)]),
    ];
    let r = run("hrrn", jobs);
    let free = step(&r, "Inc", 0).end;
    assert_eq!(free, 404.0, "precondition: the blocker frees Inc at 404");
    assert_waiting(&r, "Inc", &[1, 2, 3], free);
    assert_eq!(step_order(&r, "Inc"), [0, 2, 1, 3], "HRRN: max (wait + service)/service at each free instant gives Z, then X (old, long) ahead of Y (young, short)");
}
