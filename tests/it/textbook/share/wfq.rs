//! wfq: Weighted Fair Queueing (Demers, Keshav & Shenker, SIGCOMM 1989; Parekh & Gallager
//! 1993, PGPS). System virtual time V(t) advances in real time at rate 1 / (sum of the weights
//! of backlogged flows), emulating GPS. A packet of flow i arriving at t gets
//! `S = max(F_prev_i, V(t))`, `F = S + L / w_i` with L its real length; a free server sends the
//! queued packet with the smallest F, never interrupting one. Service stays within one maximum
//! packet of GPS; with equal weights and equal sizes it is FIFO.
//!
//! Lab form: flow = experiment, packet = one step stamped when it becomes ready at the
//! instrument, L = that step's real minutes, server = `Inc`, weight = tickets. Assumes V(t) is
//! GPS virtual time, so a plate's few-minute trip back to storage between two steps (Q3)
//! moves V by a few minutes' worth, not by a whole step.

use super::{INC, STEP, assert_saturated, incubations, newcomer, newcomer_gap, run_shares, two_to_one, two_to_one_balance, window};

/// Equal weights and equal sizes. Scenario: six one-plate experiments at t=0, 100 tickets
/// each, each ONE incubation then measurement: two 10-min packets per flow at `Inc`. The hotel
/// releases a plate every 3 min, so first packets reach `Inc` at ~3.5, 6.5, ..., 18.5 in id
/// order, faster than `Inc` serves them.
///
/// By hand (GPS virtual time, w = 1): V gains 3, 1.5, 1, 0.75, 0.6 over the five 3-min gaps
/// (rate 1 / number backlogged), so the first packets' tags are F1 = V(a) + 10 = 10, 13,
/// 14.5, 15.5, 16.25, 16.85. A flow's second packet is `max(F1, V) + 10 >= 20`, behind every
/// first packet. So `Inc` serves 0,1,2,3,4,5 (FIFO by ready time among first packets), then
/// the second packets in the same tag order: [0,1,2,3,4,5,0,1,2,3,4,5]. (Plain FIFO by step
/// ready time is NOT the textbook claim once a flow has several packets: it would put 0's
/// measurement, ready at ~13.5, ahead of 4's first step; equal-weight WFQ is fair queueing.)
///
/// Today: `Inc` serves [0,1,0,2,1,3,2,4,3,5,4,5]: experiment 0's measurement goes before the
/// first packets of 2..5, which were waiting with smaller tags.
#[test]
fn equal_weights_serve_packets_in_finish_tag_order() {
    let r = run_shares("wfq", (0..6).map(|_| incubations(0.0, 1)).collect(), &[100; 6], 42);
    let first: Vec<(usize, f64)> = (0..6).map(|i| (i, r.at(INC).into_iter().find(|v| v.experiment_id == i).expect("visit").arrive)).collect();
    assert!(first.windows(2).all(|p| p[0].1 < p[1].1), "precondition: first packets reach Inc in id order, got {first:?}");
    assert!(r.at(INC).iter().filter(|v| v.start > v.arrive).count() >= 4, "precondition: a queue forms at Inc");
    assert_eq!(r.order_at(INC), [0, 1, 2, 3, 4, 5, 0, 1, 2, 3, 4, 5], "WFQ: equal weights and sizes are served in finish-tag order");
}

/// PGPS bound on weighted shares. Scenario (`two_to_one`): four one-plate experiments at t=0,
/// 20 incubations + measurement each (21 packets of 10 min); tickets 200, 200, 100, 100.
///
/// By hand: under GPS each heavy flow gets 1/3 of `Inc` and each light 1/6 while all four are
/// backlogged; PGPS keeps each flow within one maximum packet (10 min) of its GPS service, so
/// at EVERY prefix of the window `|heavy - 2 x light| <= (1 + 1 + 2 + 2) x 10 = 60 min`
/// (textbook simulation with GPS virtual time: 401 vs 200, worst 1, with or without a 3-min
/// storage round trip between steps).
///
/// Today: the four rotate at `Inc` with equal minutes; the balance grows to hundreds.
#[test]
fn weighted_flows_stay_within_one_packet_of_gps() {
    let r = two_to_one("wfq", 20);
    let w = window(&r, &[0, 1, 2, 3]);
    assert_saturated(&r, w, 40.0);
    let (worst, heavy, light) = two_to_one_balance(&r);
    assert!(
        worst <= 6.0 * STEP,
        "WFQ/PGPS: service must track the GPS 2:1 share within one packet per flow; \
         heavy {heavy} vs light {light} min in {w:?}, worst prefix |heavy - 2 light| = {worst}"
    );
}

/// No credit for absence: a flow's first packet is stamped `max(F_prev, V(arrival))`, and with
/// no previous packet that is V(arrival). Scenario (`newcomer`): 0 and 1 (100 tickets) start
/// at t=0 with 30 incubations; 2 (100 tickets) arrives at t=200 with 20.
///
/// By hand: by t~203 V has advanced ~100 min / 100 tickets; the newcomer's tags start there,
/// level with the incumbents', so all three share `Inc` evenly from its arrival: at every
/// prefix any two differ by at most `3 x 10 = 30 min`.
///
/// Today: the newcomer takes 7 slices in a row on arrival (203.5-273.5), as if credited for the
/// 200 minutes before it existed.
#[test]
fn a_new_flow_gets_no_credit_for_time_before_it_arrived() {
    let r = newcomer("wfq");
    let w = window(&r, &[0, 1, 2]);
    assert!(w.0 > 200.0, "the newcomer reaches Inc after its t=200 submission, got {w:?}");
    assert_saturated(&r, w, 30.0);
    let gap = newcomer_gap(&r);
    assert!(gap <= 3.0 * STEP, "WFQ: a new flow is stamped at V(arrival); worst pairwise prefix gap {gap} min in {w:?}");
}
