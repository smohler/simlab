//! The port over the wire: what the walk sees when the fleet answers, and what it
//! sees when the fleet refuses. The stub queue is the same one `cloudtests.rs`
//! drives — a real socket, hand-written replies.

use super::*;
use super::super::BATCH_PATH;
use crate::transport::device_id;
use crate::transport::Silence;
use crate::parameters::Parameters;
use crate::transport::settle;
use super::super::stub::*;
use std::collections::BTreeSet;
use std::time::Duration;

/// S-97: `submit` never waits, so the fleet holds as many tasks as the walk hands over —
/// before this it was one round trip per submit and the fleet was never asked to do two
/// things at once. S-181: and the four tasks reach the queue as ONE request, because a
/// LIST is what behavior 2's queue has to be given before it can select against the lab.
///
/// The stub is the count: FIVE replies for four operations — one submission and four
/// status answers. A per-operation POST would leave the stub thread waiting on a fifth
/// connection that never comes and `join` would hang.
///
/// Per-device depth 1 is ASSERTED, not enforced: the transport caps nothing, and each
/// device here books exactly one task's 30 minutes only because the four operations
/// name four distinct nodes. Choosing nodes is the 30 schedulers' job.
#[test]
fn four_devices_hold_four_tasks_at_once() {
    let graph = facility(3, 6);
    let mut replies = vec![accepted()];
    replies.extend(std::iter::repeat_n(json_reply(DONE), 4));
    let (url, queue) = serve(replies);
    let mut cloud = Cloud::new(url, "wf-9", &graph).since(epoch(), 1.0);
    let nodes = [3, 4, 5, 6];

    let tickets: BTreeSet<Ticket> = nodes.iter().map(|&n| cloud.submit(op(n))).collect();

    assert_eq!(cloud.outstanding(), 4, "the wire is serial again: {} outstanding", cloud.outstanding());
    assert_eq!(cloud.submitted(), 4, "four operations, however many requests they take");
    assert_eq!(cloud.performed(), 0, "nothing has answered yet");
    assert_eq!(tickets.len(), 4, "two of the four visits share a ticket");

    let answered: BTreeSet<Ticket> =
        (0..4).map(|_| cloud.next_completion().expect("one answer per task").0).collect();

    // The wire itself is the witness, not the counter: ONE POST carrying all four tasks,
    // and it lands before the first status GET — so all four were genuinely outstanding
    // rather than four serial round trips that happened to leave a count of 4 behind.
    let requests = queue.join().expect("stub thread");
    let posts: Vec<&String> = requests.iter().filter(|r| r.starts_with("POST ")).collect();
    assert_eq!(posts.len(), 1, "four operations took {} requests: {requests:?}", posts.len());
    assert!(posts[0].starts_with(&format!("POST {BATCH_PATH} ")), "{}", posts[0]);
    // In SUBMISSION order, because order is the schedule: the per-device queue is read at
    // index 0, so a round the queue stored back-to-front would re-rank the host's ranking.
    let carried: Vec<String> = batch_of(posts[0]).into_iter().map(|t| t.device_id).collect();
    assert_eq!(carried, nodes.map(device_id).to_vec(), "the round did not carry the four in order");
    assert!(requests[0].starts_with("POST "), "a status poll came before the round");
    assert_eq!(answered, tickets, "the answers did not name the tasks that were submitted");
    assert_eq!(cloud.outstanding(), 0, "a settled task stayed on the wire");
    assert!(cloud.next_completion().is_none(), "an empty fleet answered anyway");
    assert!(cloud.failure().is_none(), "{:?}", cloud.failure());
    // S-126: four answers off the wire is four visits a device performed.
    assert_eq!(cloud.performed(), 4, "the fleet's own work was not counted");
    for n in nodes {
        assert_eq!(cloud.calendar().booked_minutes(n), 30.0, "device {n} was double-booked");
    }
}

/// The fleet's stamps become the visit AND the host's booking: a node the fleet
/// held until minute 160 must not be offered to the next dot before then.
///
/// What is booked is the WORK window `[arrival + idle, departure)` — 30 minutes, not
/// the 35.5 from the dot's arrival. The 5.5 the fleet spent queueing is time the device
/// demonstrably was not working, and booking it would mark the instrument busy in a
/// calendar the 30 schedulers rank on (S-64). `Busy::reserve` books the same span
/// locally, so this is the two transports agreeing on what a calendar means.
#[test]
fn a_completed_visit_is_booked_from_the_devices_own_stamps() {
    let graph = facility(3, 6);
    let (url, queue) = serve(vec![accepted(), json_reply(DONE)]);
    let mut cloud = Cloud::new(url, "wf-9", &graph).since(epoch(), 1.0);

    let done = settle(&mut cloud, op(3));

    let _ = queue.join();
    assert_eq!(done, Completion { arrival: 124.5, departure: 160.0, idle: 5.5 });
    assert!(cloud.failure().is_none(), "{:?}", cloud.failure());
    assert!(cloud.calendar().free_at(3) >= 160.0, "node 3 is free at {}", cloud.calendar().free_at(3));
    assert_eq!(cloud.calendar().booked_minutes(3), 30.0, "the fleet's queueing wait was booked");
}

/// A refused submit ends the run: the error is latched, the walk gets a zero-cost
/// placeholder it cannot mistake for work, and NOTHING further goes on the wire.
/// `submitted()` is the proof — it counts every task the transport put on the wire,
/// so a second attempt would read 2.
#[test]
fn a_refused_submit_latches_the_error_and_stops_the_wire() {
    let graph = facility(3, 6);
    let (url, _queue) = stub("503 Service Unavailable");
    let mut cloud = Cloud::new(url, "wf-9", &graph).since(epoch(), 1.0);

    let refused = settle(&mut cloud, op(3));
    let why = cloud.failure().expect("the wire error is latched").to_string();
    let after = settle(&mut cloud, op(3));

    assert!(why.contains("503"), "{why}");
    assert_eq!(refused, Completion { arrival: 120.0, departure: 120.0, idle: 0.0 });
    assert_eq!(after, Completion { arrival: 120.0, departure: 120.0, idle: 0.0 });
    assert_eq!(cloud.failure(), Some(why.as_str()), "the FIRST error is the run's error");
    assert_eq!(cloud.submitted(), 1, "the latch let another task onto the wire");
    // S-126: a placeholder is not work, so neither attempt counts as a visit performed.
    assert_eq!(cloud.performed(), 0, "a latched run credited the fleet with {} visits", cloud.performed());
}

/// A latched transport books nothing either: a placeholder that reserved an
/// instrument would leave the calendar describing work no device did.
#[test]
fn a_latched_transport_books_no_instrument() {
    let graph = facility(3, 6);
    let (url, _queue) = stub("500 Internal Server Error");
    let mut cloud = Cloud::new(url, "wf-9", &graph).since(epoch(), 1.0);

    settle(&mut cloud, op(3));

    assert_eq!(cloud.calendar().free_at(3), 0.0, "node 3 was booked by a failed visit");
}

/// A device that REFUSES (S-62) does not end the run and does not become a visit: the walk
/// gets a non-visit that charges the TRIP and no work (S-121 — `earliest_start + transit`,
/// unlike a 503's flat placeholder above, where no dot ever moved), the calendar is untouched,
/// and `refused()` names the instrument ONCE for the event core (`engine/core/failure.rs`).
#[test]
fn a_devices_refusal_is_reported_to_the_walk_and_books_nothing() {
    let graph = facility(3, 6);
    let body = r#"{"task_id":"wf-9-op1","workflow_id":"wf-9","status":"failed",
        "error":"gripper jammed","started_at":null,"completed_at":null}"#;
    let (url, queue) = serve(vec![accepted(), json_reply(body)]);
    let mut cloud = Cloud::new(url, "wf-9", &graph).since(epoch(), 1.0);

    let refused = settle(&mut cloud, op(3));

    let _ = queue.join();
    assert_eq!(refused, Completion { arrival: 124.5, departure: 124.5, idle: 0.0 });
    assert_eq!(cloud.calendar().free_at(3), 0.0, "a refused task booked the instrument anyway");
    assert!(cloud.failure().is_none(), "a refusal ended the run: {:?}", cloud.failure());
    assert_eq!(cloud.refused(), Some(3), "the walk was not told which device refused");
    assert_eq!(cloud.refused(), None, "the refusal outlived the visit that caused it");
    // S-126: refused is not performed. Counting it would report a fleet doing the work
    // it had just declined.
    assert_eq!(cloud.performed(), 0, "a refusal counted as a visit the device performed");
}

/// `peek` answers from the host's prediction and touches no socket — the URL here
/// is a port nothing listens on, and the call still returns. A passive visit holds
/// no instrument, and net's vocabulary has no operation for one.
#[test]
fn a_passive_visit_is_answered_from_the_hosts_own_calendar() {
    let graph = facility(3, 6);
    let mut cloud = Cloud::new("http://127.0.0.1:1", "wf-9", &graph).since(epoch(), 1.0);

    let peeked = cloud.peek(op(3));

    assert_eq!(peeked, Completion { arrival: 124.5, departure: 154.5, idle: 0.0 });
    assert!(cloud.failure().is_none(), "a peek must not fail a run");
    assert_eq!(cloud.submitted(), 0, "a peek put a task on the wire");
    // S-126: the trash chute's visit. Real, recorded, and performed by no device — which
    // is why the run reports the fleet's SHARE rather than a bare count.
    assert_eq!(cloud.performed(), 0, "a peek was credited to the fleet");
}

/// S-98: a device that goes quiet is rerouted around, not fatal. The transport's half, which is
/// all of it that lives here since rebuild slice 5b deleted the walk this test used to drive
/// (`paths::dispatch_or_reroute`): a task nobody answers within the patience comes back as a
/// REFUSAL naming its instrument, counted as a timeout, never as a wire error and never as work.
/// What the run does with a refusal (the instrument down for `downtime`, the work routed again
/// through the rule) is the event core's, pinned in `engine/core/tests/failure.rs`.
#[test]
fn a_silent_device_is_answered_as_a_refusal_instead_of_ending_the_run() {
    let graph = facility(3, 6);
    let mut cloud = Cloud::new(one_silent_task("wf-9-op1"), "wf-9", &graph)
        .since(epoch(), 1.0)
        .patience(Duration::from_millis(80));

    cloud.submit(op(3));
    let (_, settled) = cloud.next_completion().expect("the silent task is answered");

    assert!(matches!(settled, crate::transport::Settled::Refused(_)), "silence was not a refusal: {settled:?}");
    assert_eq!(cloud.refused(), Some(3), "the core was not told which device went quiet");
    // S-126: one task, one silence, no visit. A lost device must not read as work.
    assert_eq!(cloud.performed(), 0, "the silent device was counted as having performed");
    // S-146: and the silence is still SEPARABLE afterwards: a device that declined and a device
    // that never spoke are the same `Settled::Refused` to the core.
    assert_eq!(cloud.timed_out(), 1, "the host's own giving-up went unrecorded");
    assert!(cloud.failure().is_none(), "silence ended the run: {:?}", cloud.failure());
}

/// The core's bound on one entry's attempts (`engine::core::MAX_ATTEMPTS`).
const MAX_ATTEMPTS: usize = crate::engine::core::MAX_ATTEMPTS as usize;

/// S-146's case: a queue that accepts every submission and completes nothing. Each operation is
/// offered `MAX_ATTEMPTS` times and given up on, recorded as having happened nowhere, and the
/// run still ENDS. So the count is the only thing that can tell the reader, and the sentence it
/// produces is what is asserted here. Since rebuild slice 5b, through the event core over a
/// one-experiment week: every planned operation of it is offered 8 times.
#[test]
fn a_queue_that_completes_nothing_reports_every_operation_as_unanswered() {
    let params = Parameters { bpa_num: 3, ipb_num: 6, downtime: 90.0, total_experiments: 1, samples_max: 1, steps_max: 1, ..Parameters::default() };
    let graph = facility(3, 6);
    let events = crate::demand::generate(&params, 7);
    let mut cloud = Cloud::new(never_answers(), "wf-9", &graph)
        .since(epoch(), 1.0)
        .patience(Duration::from_millis(40));
    let setup = crate::engine::core::Setup::new(&graph, &params, &events, 7);
    let r = crate::engine::core::run(&setup, &crate::scheduler::Fcfs, &mut cloud, &mut crate::transport::Virtual::default());

    assert_eq!(r.completed, 1, "the run did not end");
    assert!(cloud.submitted() >= 2 * MAX_ATTEMPTS && cloud.submitted().is_multiple_of(MAX_ATTEMPTS), "the work was not offered 8 times per operation: {}", cloud.submitted());
    assert_eq!(cloud.timed_out(), cloud.submitted(), "a timeout went uncounted");
    assert_eq!(cloud.performed(), 0, "a fleet that answered nothing was credited with work");
    assert_eq!(r.abandoned, cloud.submitted() / MAX_ATTEMPTS, "every operation given up on is reported");
    assert!(cloud.failure().is_none(), "silence is not a wire error: {:?}", cloud.failure());

    let silence = Silence { timed_out: cloud.timed_out(), submitted: cloud.submitted() };
    let note = silence.note().expect("a wholly silent fleet has something to say");
    assert!(note.contains(&format!("{0} of {0} operations timed out", cloud.submitted())), "{note}");
    assert!(note.starts_with("NOT A FLEET MEASUREMENT"), "{note}");
}
