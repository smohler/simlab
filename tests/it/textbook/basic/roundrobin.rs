//! roundrobin: Round-Robin scheduling. Source: Silberschatz, Galvin and Gagne, Operating
//! System Concepts 10e, sec. 5.3.3; Tanenbaum, Modern Operating Systems 4e, sec. 2.4.3.
//! The ready queue is a circular FIFO. The head runs one quantum, then goes to the tail. With
//! n jobs ready, none waits more than (n-1)q. Here the quantum is one step, and preemption
//! happens only between steps (user decision).
//!
//! These tests are about RR scheduling, not round-robin task assignment (cyclic dispatch,
//! Harchol-Balter ch. 24), which is what the code does today.

use super::{lasting, one, order_lasting};
use crate::harness::{chain, file, run};

const RULE: &str = "roundrobin";

/// **Property (Silberschatz 5.3.3, bounded wait):** with n jobs ready and quantum q, no
/// job waits more than (n-1)q for the instrument. A long multi-step job cannot hold it
/// while short jobs wait.
///
/// **Scenario:** [`one`]. E0 at 0: six consecutive incubate 60. E1-E4 at 0: one incubate
/// 60 each (audit `longfirst`).
///
/// **By hand:** the plates reach Inc at E0 3, E1 6, E2 9, E3 12, E4 15. E0 runs 3-63, then
/// goes to the tail, behind E1-E4. E1 runs 63-123, E2 123-183, E3 183-243, E4 243-303. Each
/// short's measurement joins the tail later. The shorts wait 57, 114, 171 and 228 min,
/// all <= (n-1)q = 4 x 60 = 240.
///
/// **Today:** E0 runs 3-63 and 63-123 back to back. E4 waits from 15 to 493 (478 min) and
/// E3 waits 356. roundrobin is fcfs with load-blind cyclic instrument choice, which has
/// nothing to rotate on one incubator.
///
/// **Assumes:** quantum = one step. Q3 only as the physical means by which E0 leaves
/// between steps.
#[test]
fn roundrobin_a_long_job_cannot_hold_the_incubator_while_short_jobs_wait() {
    let mut experiments = vec![chain(0.0, &[("Single/Long", 60.0); 6])];
    experiments.extend((0..4).map(|_| chain(0.0, &[("Single/Long", 60.0)])));
    let r = run(RULE, &one(), &file(experiments));
    let first = lasting(&r, "Inc", 60.0)[0];
    assert_eq!((first.experiment_id, first.end), (0, 63.0), "precondition: E0's first step holds Inc until 63");
    let shorts: Vec<_> = lasting(&r, "Inc", 60.0).into_iter().filter(|v| v.experiment_id != 0).collect();
    assert!(shorts.len() == 4 && shorts.iter().all(|v| v.arrive < 63.0), "precondition: E1-E4 are all ready before E0's first slice ends");
    for s in shorts {
        let wait = s.start - s.arrive;
        assert!(wait <= 240.0, "RR bounded wait: E{} waited {wait} min, more than (n-1)q = 240", s.experiment_id);
    }
}

/// **Property (Tanenbaum 2.4.3, rotation):** after its quantum, a job goes to the tail of
/// the ready queue, so jobs that are all ready take turns one quantum at a time.
///
/// **Scenario:** [`one`]. A, B, C (E0, E1, E2) at 0, each three consecutive incubate 60.
///
/// **By hand:** the plates reach Inc at A 3, B 6, C 9. A1 runs 3-63, then A goes to the
/// tail. B1 63-123, C1 123-183, A2 183-243, B2 243-303, C2 303-363, A3 363-423,
/// B3 423-483, C3 483-543. Each job's next request reaches the tail after its own step
/// ends, and so after both others were already queued. The measurements (5 min) reach the
/// tail after each job's last step, and are not in the sequence asserted. The 60-min
/// order is [0, 1, 2, 0, 1, 2, 0, 1, 2].
///
/// **Today:** [0, 0, 1, 0, 1, 2, 1, 2, 2]: booking-pass order, with A booking two steps
/// before B books one.
///
/// **Assumes:** quantum = one step. The storage pass between steps (Q3) is shorter than a
/// step.
#[test]
fn roundrobin_rotates_jobs_one_step_per_turn() {
    let r = run(RULE, &one(), &file((0..3).map(|_| chain(0.0, &[("Single/Long", 60.0); 3])).collect()));
    let first = lasting(&r, "Inc", 60.0)[0];
    assert_eq!((first.experiment_id, first.end), (0, 63.0), "precondition: A's first step holds Inc until 63");
    for e in [1, 2] {
        assert!(r.start(e, "Inc") >= 63.0 && r.at("Inc").iter().any(|v| v.experiment_id == e && v.arrive < 63.0), "precondition: E{e} is ready before A's first slice ends");
    }
    assert_eq!(order_lasting(&r, "Inc", 60.0), [0, 1, 2, 0, 1, 2, 0, 1, 2], "RR: ready jobs take Inc one step per turn, in rotation");
}
