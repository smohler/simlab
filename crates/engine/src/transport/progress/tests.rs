//! The sink with no fleet in the way.
//!
//! Every claim is made against a [`Run`] instance, never the process slot: every `Cloud` in the
//! suite arms that slot, and a threaded runner would have each test reading another's run.

use super::*;
use crate::parameters::Parameters;
use proptest::prelude::*;

fn facility() -> Graph {
    Graph::build(&Parameters { bpa_num: 2, ipb_num: 4, ..Default::default() })
}

/// A real hop, so `from != node`: an operation whose origin equalled its target would draw
/// no segment at all, and every claim below would pass on an empty trail.
fn op(node: usize, experiment: usize) -> Operation {
    Operation {
        node, from: (node + 1) % 8, transit: 4.0, duration: 30.0, earliest_start: 60.0,
        experiment, measuring: false,
    }
}

fn done(arrival: f64) -> Settled {
    Settled::Done(Completion { arrival, departure: arrival + 30.0, idle: 5.0 })
}

#[test]
fn a_submitted_operation_is_in_flight_until_it_answers() {
    let mut run = Run::new(&facility());
    run.submitted(op(3, 7));
    let mid = run.snapshot(false);
    assert_eq!(mid.submitted, 1);
    assert_eq!(mid.active, vec![Active { node: 3, experiment: 7 }]);
    assert_eq!(mid.completed, 0);

    run.settled(op(3, 7), &done(100.0));
    let end = run.snapshot(false);
    assert!(end.active.is_empty(), "answered work is not still in flight");
    assert_eq!(end.completed, 1);
}

/// The stamps travel unchanged: this is the device's own report, and rounding or re-deriving
/// any of the three here would put a number on screen no device produced.
#[test]
fn a_finished_visit_keeps_the_stamps_the_device_reported() {
    let mut run = Run::new(&facility());
    run.submitted(op(2, 1));
    run.settled(op(2, 1), &done(412.5));
    assert_eq!(
        run.snapshot(false).done,
        vec![Done { node: 2, from: 3, experiment: 1, arrival: 412.5, departure: 442.5, idle: 5.0 }]
    );
}

/// A refusal counts and draws nothing. No work happened, so a `Done` for it would be a
/// zero-length visit — which reads as an instrument that worked instantly.
#[test]
fn a_refusal_is_counted_and_never_drawn() {
    let mut run = Run::new(&facility());
    run.submitted(op(5, 2));
    run.settled(op(5, 2), &Settled::Refused("device down".into()));
    let after = run.snapshot(false);
    assert_eq!((after.refused, after.completed), (1, 0));
    assert!(after.done.is_empty());
    assert!(after.active.is_empty());
}

/// A converge group submits several identical operations, and each answer must clear exactly
/// one — matching on `(node, experiment)` and removing every match would empty the in-flight
/// list on the first answer and draw the fleet as idle while it worked.
#[test]
fn identical_operations_retire_one_at_a_time() {
    let mut run = Run::new(&facility());
    for _ in 0..3 {
        run.submitted(op(6, 4));
    }
    run.settled(op(6, 4), &done(10.0));
    assert_eq!(run.snapshot(false).active.len(), 2);
    run.settled(op(6, 4), &done(20.0));
    assert_eq!(run.snapshot(false).active.len(), 1);
}

/// The tail is capped but the COUNT is not: a poller must be able to tell a 300-visit run from
/// a 256-visit one, which a truncated list alone cannot say.
#[test]
fn the_visit_tail_is_capped_and_the_count_is_not() {
    let mut run = Run::new(&facility());
    for i in 0..(KEEP + 44) {
        run.submitted(op(1, i));
        run.settled(op(1, i), &done(i as f64));
    }
    let after = run.snapshot(false);
    assert_eq!(after.done.len(), KEEP);
    assert_eq!(after.completed, KEEP + 44);
    assert_eq!(after.done[0].experiment, 44, "the OLDEST is what is dropped");
}

#[test]
fn the_graph_travels_only_when_asked_for() {
    let run = Run::new(&facility());
    assert!(run.snapshot(false).graph.is_none());
    assert_eq!(run.snapshot(true).graph.unwrap().nodes.len(), 8);
}

/// The one claim about the process slot, and the one that matters: a snapshot exists after
/// arming and reports the run just armed, not a previous one's totals.
#[test]
fn arming_the_process_slot_starts_a_run_from_zero() {
    arm(&facility());
    submitted(op(0, 0));
    settled(op(0, 0), &done(1.0));
    arm(&facility());
    let fresh = snapshot(false).expect("armed");
    assert_eq!((fresh.submitted, fresh.completed, fresh.done.len()), (0, 0, 0));
}

/// S-169: the minutes a bring-up spends before its first operation are a state a poller can
/// SEE. The counts alone cannot say it — a deploying fleet and a run that never started are both
/// zero — and the facility travels early on purpose, so the lab being waited for can be drawn.
#[test]
fn a_deploying_run_says_so_and_carries_the_facility_it_is_waiting_for() {
    let snap = Run::deploying(&facility()).snapshot(true);
    assert_eq!(snap.phase, Phase::Deploying);
    assert_eq!(snap.submitted, 0, "nothing is in flight before the fleet is up");
    assert!(snap.active.is_empty() && snap.done.is_empty());
    assert_eq!(snap.graph.map(|g| g.nodes.len()), Some(8), "no lab to draw while deploying");
}

/// The phase has to MOVE when the walk begins, or a run dispatching operations would still read
/// as a fleet coming up. `Cloud::new` arms over the bring-up, which is what makes this the
/// transition rather than two independent states.
#[test]
fn arming_the_walk_supersedes_the_bring_up() {
    assert_eq!(Run::deploying(&facility()).snapshot(false).phase, Phase::Deploying);
    assert_eq!(Run::new(&facility()).snapshot(false).phase, Phase::Running);
}

/// A poller compares a name, so the wire has to carry one: `phase: 1` would make the web half
/// depend on the declaration order of an enum it cannot see.
#[test]
fn the_phase_reaches_a_poller_as_a_name() {
    let snap = Run::deploying(&facility()).snapshot(false);
    let json = serde_json::to_string(&snap).expect("a snapshot serializes");
    assert!(json.contains("\"phase\":\"deploying\""), "{json}");
}

/// The one number that moves while a bring-up is blocked. Without it every poll for four
/// minutes returns identical bytes, which is exactly what a hung run looks like.
#[test]
fn elapsed_grows_so_a_poller_can_tell_working_from_hung() {
    let run = Run::deploying(&facility());
    let first = run.snapshot(false).elapsed_secs;
    std::thread::sleep(std::time::Duration::from_millis(20));
    let later = run.snapshot(false).elapsed_secs;
    assert!(later > first, "elapsed stood still: {first} then {later}");
}

proptest! {
    /// The identity a live view rests on: what is drawn as in flight is what was accepted minus
    /// what was answered. If this can drift, the lab shows work no device is doing.
    #[test]
    fn in_flight_is_accepted_minus_answered(answers in prop::collection::vec(any::<bool>(), 0..40)) {
        let mut run = Run::new(&facility());
        for i in 0..answers.len() {
            run.submitted(op(i % 8, i));
        }
        for (i, ok) in answers.iter().enumerate() {
            let outcome = if *ok { done(i as f64) } else { Settled::Refused("no".into()) };
            run.settled(op(i % 8, i), &outcome);
        }
        let after = run.snapshot(false);
        prop_assert_eq!(after.submitted, answers.len());
        prop_assert_eq!(after.completed + after.refused, answers.len());
        prop_assert!(after.active.is_empty());
    }
}
