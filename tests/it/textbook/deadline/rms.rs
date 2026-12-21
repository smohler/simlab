//! RMS, Rate-Monotonic Scheduling (Liu & Layland, J.ACM 20(1), 1973; Buttazzo, *Hard
//! Real-Time Computing Systems*, ch. 4). Fixed-priority scheduling of PERIODIC tasks: a
//! task's static priority rises with its rate (shorter period T, higher priority), every job
//! of the task inherits it, and the highest-priority ready job runs. Aperiodic jobs have no
//! period; without a server task (Lehoczky, Sha & Strosnider 1987) they are served in the
//! BACKGROUND, below every periodic job. Lab adaptation: an instrument is a processor and
//! preemption happens only between steps; a running step is never interrupted.
//!
//! What the inputs can express (the nearest honest representation): a periodic job is one
//! `DemandEvent` with `period: Some(T)`, as `streams::generate_periodic` emits it, and a
//! task is the set of jobs released every T. Neither carries a task id, and an experiment
//! file cannot declare `period` (`deny_unknown_fields`). So each job is declared in the
//! file at its release time and its task's period is set on the event via `run_with`'s
//! tweak; task identity is implied by equal periods and release times T apart. MISSING
//! input: a `period` (or `task`) field in the experiment file and a task id on
//! `DemandEvent`. Aperiodic work is `period: None`.
//!
//! Today rms ranks on period only at storage admission (audit P1), and an aperiodic job gets
//! the proxy period `1/(samples*steps)` = 1, which beats every real period: background work
//! goes first (audit run rp.json: periodic mean wait 94.9 min against 39.7 under fcfs).

use super::{INC, LAB, blocker_frees, visit, waiting_at};
use crate::harness::{Run, chain, file, run_with, SEED};

/// Run rms on `jobs` (submit, incubate minutes), giving experiment `i` the period `periods[i]`.
fn periodic(jobs: &[(f64, f64)], periods: &'static [Option<f64>]) -> Run {
    let f = file(jobs.iter().map(|&(t, d)| chain(t, &[("Single/Long", d)])).collect());
    let r = run_with("rms", LAB, &f, SEED, |_, events| events.iter_mut().for_each(|e| e.period = periods[e.experiment_id]));
    for (e, &(t, _)) in jobs.iter().enumerate() {
        assert_eq!(r.of(e)[0].arrive, t, "precondition: experiment {e} is the job submitted at {t}, so its period is {:?}", periods[e]);
    }
    r
}

/// Precondition: the blocker (exp 0, a 50-min incubate) frees the Incubator at 54.5 with
/// `waiting` all queued there.
fn blocked(r: &Run, waiting: &[usize]) -> f64 {
    let t = blocker_frees(r);
    assert_eq!(t, 54.5, "precondition: the blocker frees the Incubator at 54.5");
    waiting_at(r, waiting, t);
    t
}

/// A short-period task's job overtakes a long-period task's job that has waited longer.
///
/// Tasks on [`LAB`] (each job one incubate; every measurement 10 min on the same Incubator):
/// A, T = 400, job at 0 (50 min, the blocker: Incubator 4.5-54.5); B, T = 300, job at 10
/// (20 min, at the Incubator from 14.5); C, T = 60, jobs at 20, 80, 140 (10 min each; the
/// first at the Incubator from 24.5). Utilization (incubate + measure) 60/400 + 30/300 +
/// 20/60 = 0.58, under the n = 3 Liu-Layland bound 0.780.
///
/// By hand, at 54.5: ready are B's job (T 300, since 14.5), C's first job (T 60, since
/// 24.5) and A's measurement (T 400). RMS runs C's job, 54.5-64.5; B's job and A's
/// measurement both start later. FIFO would run B (it arrived first).
///
/// Today: A's measurement 54.5-64.5, B 64.5-84.5, C's job only at 94.5 (booking order).
#[test]
fn a_shorter_period_job_overtakes_a_longer_period_job_that_waited_longer() {
    const T: &[Option<f64>] = &[Some(400.0), Some(300.0), Some(60.0), Some(60.0), Some(60.0)];
    let r = periodic(&[(0.0, 50.0), (10.0, 20.0), (20.0, 10.0), (80.0, 10.0), (140.0, 10.0)], T);
    let t = blocked(&r, &[1, 2]);
    assert!(visit(&r, 1, INC, 0).arrive < visit(&r, 2, INC, 0).arrive, "precondition: B's job arrives before C's");
    let (c, b, a_measure) = (visit(&r, 2, INC, 0).start, visit(&r, 1, INC, 0).start, visit(&r, 0, INC, 1).start);
    assert_eq!(c, t, "RMS: when the Incubator frees at {t} the shortest-period task's job (T 60) starts; it started at {c}");
    assert!(c < b && c < a_measure, "RMS: the T-60 job goes before the T-300 job ({b}) and the T-400 measurement ({a_measure}); it started at {c}");
}

/// Aperiodic work runs in the background: it never goes ahead of a periodic job that is
/// waiting for the same instrument.
///
/// Jobs on [`LAB`]: A, periodic T = 400, at 0 (50 min, the blocker: Incubator 4.5-54.5);
/// X, APERIODIC (`period: None`), at 5 (20 min, at the Incubator from 9.5); B, periodic
/// T = 300, at 10 (20 min, at the Incubator from 14.5).
///
/// By hand (RMS, aperiodic in the background), at 54.5: ready are X (since 9.5), B (since
/// 14.5) and A's measurement (T 400) if A's plate stayed. B runs 54.5-74.5; A's measurement
/// and B's measurement follow (in either order, depending on when each is ready); X starts
/// only after both B's incubate and A's measurement, no earlier than 84.5.
///
/// Today: A's measurement at 54.5, then X at 64.5 (proxy period 1 < 300), B only at 94.5.
#[test]
fn aperiodic_work_never_goes_ahead_of_waiting_periodic_work() {
    const T: &[Option<f64>] = &[Some(400.0), None, Some(300.0)];
    let r = periodic(&[(0.0, 50.0), (5.0, 20.0), (10.0, 20.0)], T);
    let t = blocked(&r, &[1, 2]);
    let (x, b, a_measure) = (visit(&r, 1, INC, 0).start, visit(&r, 2, INC, 0).start, visit(&r, 0, INC, 1).start);
    assert_eq!(b, t, "RMS: when the Incubator frees at {t} the waiting periodic job (T 300) starts, not the aperiodic one; it started at {b}");
    assert!(x > b && x > a_measure, "RMS background service: the aperiodic job ({x}) starts after the periodic job ({b}) and the periodic measurement ({a_measure})");
}
