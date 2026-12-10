//! `next_completion_by`'s ordering contract (rebuild slice 0), first on the `Wire` alone,
//! where every case can be stated exactly, then once over a real socket, where the fleet
//! answers out of `Local`'s order and the host must hand them over in it anyway.
//!
//! The contract: hand over the least `(departure, ticket)` answer in hand, only by the
//! horizon, and never while a task still out could settle first, which is
//! `predicted_end < departure`, or equal with the lower ticket.

use super::*;
use crate::transport::cloud::stub::*;
use crate::transport::{Completion, Devices};
use std::time::Duration;

fn op(node: usize, earliest_start: f64, transit: f64, duration: f64) -> Operation {
    Operation { node, from: node, transit, duration, earliest_start, experiment: 0, measuring: false }
}

fn done(departure: f64) -> Result<Settled, String> {
    Ok(Settled::Done(Completion { arrival: 0.0, departure, idle: 0.0 }))
}

/// A wire holding `ops` as outstanding tasks, tickets 1, 2, ... in order.
fn wire_of(ops: &[Operation]) -> Wire {
    let mut wire = Wire::default();
    for (i, &o) in ops.iter().enumerate() {
        wire.track(format!("t{i}"), o, Duration::from_secs(60));
    }
    wire
}

/// Hand over whatever may go by `horizon`, as `settle_by` would: its ticket, or `None`.
fn hand_over(wire: &mut Wire, horizon: f64) -> Option<Ticket> {
    match wire.next_by(horizon) {
        Next::Parked(i) => Some(wire.take_parked(i).0),
        Next::Held(i) => Some(wire.take_held(i).ticket),
        Next::Wait | Next::Nothing => None,
    }
}

fn waits(wire: &Wire, horizon: f64) -> bool {
    matches!(wire.next_by(horizon), Next::Wait)
}

/// Task 1 is predicted to end at 10 and has not answered; task 2 answered at 30. Task 1
/// could still settle first, so the answer in hand waits; once task 1 answers (12), it
/// goes first and task 2 after it, which is the order `Local` would pop them in.
#[test]
fn an_answer_waits_while_an_earlier_predicted_task_is_out() {
    let mut wire = wire_of(&[op(0, 0.0, 0.0, 10.0), op(1, 0.0, 0.0, 30.0)]);
    wire.hold(vec![(1, done(30.0))]);
    assert!(waits(&wire, f64::INFINITY), "handed over 30 while a task predicted at 10 was out");
    wire.hold(vec![(0, done(12.0))]);
    assert_eq!(hand_over(&mut wire, f64::INFINITY), Some(Ticket(1)));
    assert_eq!(hand_over(&mut wire, f64::INFINITY), Some(Ticket(2)));
    assert!(matches!(wire.next_by(f64::INFINITY), Next::Nothing), "an empty wire answered");
}

/// The bound includes the hop: a task out with `earliest_start + transit + duration` past
/// the answer in hand cannot beat it, so the answer goes without waiting for it.
#[test]
fn an_answer_goes_when_every_task_out_is_predicted_later() {
    let mut wire = wire_of(&[op(0, 20.0, 5.0, 16.0), op(1, 0.0, 0.0, 40.0)]);
    wire.hold(vec![(1, done(40.0))]);
    assert!(!waits(&wire, f64::INFINITY), "task 1 is predicted at 41, after 40");
    assert_eq!(hand_over(&mut wire, f64::INFINITY), Some(Ticket(2)));
}

/// Equal times break on the ticket, both ways round: an earlier-submitted task predicted
/// at the answer's own departure blocks it, a later-submitted one does not.
#[test]
fn a_tie_with_a_task_out_breaks_on_the_ticket() {
    let mut blocked = wire_of(&[op(0, 0.0, 0.0, 40.0), op(1, 0.0, 0.0, 40.0)]);
    blocked.hold(vec![(1, done(40.0))]);
    assert!(waits(&blocked, f64::INFINITY), "ticket 1, predicted at 40, could settle first");
    let mut free = wire_of(&[op(0, 0.0, 0.0, 40.0), op(1, 0.0, 0.0, 40.0)]);
    free.hold(vec![(0, done(40.0))]);
    assert_eq!(hand_over(&mut free, f64::INFINITY), Some(Ticket(1)));
}

/// Two answers in hand at one departure go in submission order.
#[test]
fn answers_in_hand_at_one_instant_go_in_ticket_order() {
    let mut wire = wire_of(&[op(0, 0.0, 0.0, 5.0), op(1, 0.0, 0.0, 5.0)]);
    wire.hold(vec![(1, done(25.0)), (0, done(25.0))]);
    assert_eq!(hand_over(&mut wire, 25.0), Some(Ticket(1)));
    assert_eq!(hand_over(&mut wire, 25.0), Some(Ticket(2)));
}

/// The horizon is inclusive, and past it the answer stays held rather than being lost.
#[test]
fn nothing_goes_past_the_horizon_and_the_answer_is_kept() {
    let mut wire = wire_of(&[op(0, 0.0, 0.0, 10.0)]);
    wire.hold(vec![(0, done(40.0))]);
    assert!(matches!(wire.next_by(39.9), Next::Nothing), "handed over 40 by a horizon of 39.9");
    assert_eq!(hand_over(&mut wire, 40.0), Some(Ticket(1)));
}

/// With nothing in hand, a task out is worth waiting for only if it could settle by the
/// horizon; otherwise the caller is told nothing settles by then.
#[test]
fn a_task_out_is_waited_for_only_if_it_could_settle_by_the_horizon() {
    let wire = wire_of(&[op(0, 30.0, 0.0, 20.0)]);
    assert!(matches!(wire.next_by(49.0), Next::Nothing), "waited for a task predicted at 50");
    assert!(waits(&wire, 50.0), "a task predicted at the horizon itself could settle by it");
}

/// A refusal is a non-visit, settled at its arrival (`earliest_start + transit`), so it
/// goes ahead of work that departs later even though its own predicted end is later.
#[test]
fn a_refusal_settles_at_its_arrival() {
    let mut wire = wire_of(&[op(0, 10.0, 2.0, 60.0), op(1, 0.0, 0.0, 20.0)]);
    wire.hold(vec![(0, Ok(Settled::Refused("down".into()))), (1, done(20.0))]);
    assert_eq!(hand_over(&mut wire, f64::INFINITY), Some(Ticket(1)), "the refusal at 12 went second");
    assert_eq!(hand_over(&mut wire, f64::INFINITY), Some(Ticket(2)));
}

/// A latched run's parked placeholder takes its place by its own departure, among the
/// held answers, rather than jumping the queue.
#[test]
fn a_parked_placeholder_is_ordered_by_its_departure() {
    let mut wire = wire_of(&[op(0, 0.0, 0.0, 5.0)]);
    wire.hold(vec![(0, done(5.0))]);
    let parked = wire.park(Settled::Done(Completion { arrival: 9.0, departure: 9.0, idle: 0.0 }));
    assert_eq!(hand_over(&mut wire, f64::INFINITY), Some(Ticket(1)));
    assert_eq!(hand_over(&mut wire, f64::INFINITY), Some(parked));
}

/// A completed status answer whose device worked `[start_ms, end_ms)` past the epoch,
/// i.e. those simulated minutes at `--time-factor 1`.
fn worked(start_ms: u32, end_ms: u32) -> String {
    json_reply(&format!(
        r#"{{"task_id":"wf-9-op1","workflow_id":"wf-9","status":"completed","error":null,
        "started_at":"2026-01-01T00:00:00.{start_ms:03}Z",
        "completed_at":"2026-01-01T00:00:00.{end_ms:03}Z"}}"#
    ))
}

/// Over a real socket. Task 1 (predicted 10) is still pending when task 2 answers at 30,
/// so a host that handed over the first answer would give task 2 first; `Local` would
/// give task 1. The host polls again, task 1 answers at 12 and is handed over first, its
/// work booked; task 2 then stays held past a horizon of 20 and goes at 30. Four requests:
/// the round, then status for 1 (pending), 2 (done), 1 (done).
#[test]
fn over_the_wire_answers_come_back_in_local_order() {
    let graph = facility(3, 6);
    let (url, queue) = serve(vec![accepted(), json_reply(PENDING), worked(0, 30), worked(0, 12)]);
    let mut cloud = Cloud::new(url, "wf-9", &graph).since(epoch(), 1.0);
    let first = cloud.submit(op(3, 0.0, 0.0, 10.0));
    let second = cloud.submit(op(4, 0.0, 0.0, 30.0));

    let (got, settled) = cloud.next_completion_by(f64::INFINITY).expect("task 1 answers");
    assert_eq!(got, first, "the later-submitted answer jumped ahead of a task predicted earlier");
    assert!(matches!(settled, Settled::Done(c) if c.departure == 12.0), "{settled:?}");
    assert_eq!(cloud.calendar().booked_minutes(3), 12.0, "task 1's work was not booked");
    assert!(cloud.next_completion_by(20.0).is_none(), "handed over 30 by a horizon of 20");
    assert_eq!(cloud.next_completion_by(30.0).map(|(t, _)| t), Some(second));
    assert!(cloud.next_completion_by(f64::INFINITY).is_none(), "an empty fleet answered");
    assert_eq!(queue.join().expect("stub thread").len(), 4);
    assert!(cloud.failure().is_none(), "{:?}", cloud.failure());
}
