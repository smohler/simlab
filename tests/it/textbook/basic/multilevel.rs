//! multilevel: multilevel queue scheduling. Source: Silberschatz, Galvin and Gagne,
//! Operating System Concepts 10e, sec. 5.3.5; Tanenbaum, Modern Operating Systems 4e,
//! sec. 2.4.3. Each job belongs permanently to a class, each class has its own queue and
//! discipline, and a lower class runs only when every higher class is empty.
//!
//! Experiment files have no `class` field (audit E1), so the classes here are stated
//! PRIORITY BANDS. The assumptions:
//! - priorities 1 and 2 share the low band, and 9 and 10 share the high band, which ranks
//!   above it;
//! - classes are served by fixed priority between classes, non-preemptively within a step;
//! - inside a band the discipline is FCFS or RR. Every job here is one step, so the two
//!   give the same order.
//!
//! If the bands are drawn differently, these scenarios must be re-banded, not weakened.

use super::{lasting, one, order_lasting, with_priority};
use crate::harness::{chain, file, run};

const RULE: &str = "multilevel";

/// **Property (Silberschatz 5.3.5, fixed priority between queues):** no lower-class step
/// starts while a higher-class plate is waiting. A late high-class plate goes next.
///
/// **Scenario:** [`one`]. E0..E4 at 0 with low-band priorities [1, 2, 1, 2, 1], each one
/// incubate 60. H = E5 at 30, priority 9 (high band), one incubate 60.
///
/// **By hand:** the Store retrieves E0-E4 by 15 and H at 30-33. The first low-band plate
/// (E0 under FCFS inside the band) runs 3-63. At 63 the other four low-band plates and the
/// high-band H (since 33) wait. The high queue is not empty, so H runs 63-123.
///
/// **Today:** H starts at 328, last. The level is only used to order storage admission
/// (which is why E1, p2, incubates first), and H arrived after the others had been admitted.
///
/// **Assumes:** the bands above, and Q1.
#[test]
fn multilevel_a_waiting_higher_class_goes_first() {
    let mut experiments: Vec<_> = [1u8, 2, 1, 2, 1].iter().map(|&p| with_priority(p, chain(0.0, &[("Single/Long", 60.0)]))).collect();
    experiments.push(with_priority(9, chain(30.0, &[("Single/Long", 60.0)])));
    let r = run(RULE, &one(), &file(experiments));
    let first = lasting(&r, "Inc", 60.0)[0];
    assert!(first.experiment_id < 5 && (first.start, first.end) == (3.0, 63.0), "precondition: a low-band plate incubates 3-63");
    let h = lasting(&r, "Inc", 60.0).into_iter().find(|v| v.experiment_id == 5).expect("H incubates");
    assert_eq!(h.arrive, 33.0, "precondition: H reaches Inc at 33, during that first incubation");
    assert_eq!(h.start, 63.0, "multilevel: the high class (H, waiting since 33) goes before any low-class plate");
}

/// **Property (Silberschatz 5.3.5, each queue has its own algorithm):** inside a class the
/// class's discipline orders the plates, not the priority value that put them in the
/// class. With FCFS (or RR on one-step jobs), plates of one band go in arrival order,
/// simultaneous arrivals by id.
///
/// **Scenario:** [`one`]. All at 0, in file order: L1 = E0 (p1), L2 = E1 (p2), H1 = E2
/// (p9), H2 = E3 (p10), each one incubate 60.
///
/// **By hand:** all four wait at the Store at 0. High band first, FCFS inside: H1 0-3,
/// H2 3-6, L1 6-9, L2 9-12. They reach Inc at H1 3, H2 6, L1 9, L2 12. H1 runs 3-63, then
/// H2, then the high measurements, then L1, then L2: the 60-min order is [2, 3, 0, 1]. The
/// assertion only needs the in-band part (H1 before H2, L1 before L2). That part also holds
/// if the Store is served plain FIFO, since then the arrivals are L1, L2, H1, H2 in id order.
///
/// **Today:** admission orders on the raw priority value, highest first (H2 before H1,
/// L2 before L1), and the instrument follows booking order. That reverses both bands.
///
/// **Assumes:** the bands above; FCFS by id for simultaneous arrivals (Q2).
#[test]
fn multilevel_keeps_arrival_order_inside_a_class() {
    let experiments = [1u8, 2, 9, 10].iter().map(|&p| with_priority(p, chain(0.0, &[("Single/Long", 60.0)]))).collect();
    let r = run(RULE, &one(), &file(experiments));
    assert_eq!(lasting(&r, "Inc", 60.0).len(), 4, "precondition: four 60-min incubations at Inc");
    let (start, order) = (|e| r.start(e, "Inc"), order_lasting(&r, "Inc", 60.0));
    assert!(start(2) < start(3), "multilevel: inside the high band H1 (p9, id 2) goes before H2 (p10, id 3); order {order:?}");
    assert!(start(0) < start(1), "multilevel: inside the low band L1 (p1, id 0) goes before L2 (p2, id 1); order {order:?}");
}
