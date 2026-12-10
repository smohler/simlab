//! S-36..S-40 over a real socket: the request is well-formed, the reported timing is
//! what comes back, a lost device is named, and a slow queue costs real time only. The
//! stub queue itself lives in `stub.rs`.

use super::super::{Devices, Settled};
use crate::transport::Completion;
use super::stub::*;
use super::*;
use super::stamps::operation_name;
use shared::task_queue::TaskAssignment as QueuedTask;
use std::time::{Duration, Instant};

/// The stamps of a settled report, or a panic naming the refusal. Every test below is
/// about the timing a working device reports; a refusal is `cloudporttests.rs`'s.
fn stamps(settled: Settled) -> Completion {
    match settled {
        Settled::Done(done) => done,
        Settled::Refused(why) => panic!("the stub refused the task: {why}"),
    }
}

/// One operation on the wire, exactly as `submit` puts a round there (S-181): a batch of one.
/// `submit` itself only BUILDS the task and defers the POST to the first `next_completion`, so a
/// test whose subject is the request asks for it here rather than driving a completion it has no
/// answer for. Returns the `task_id` the caller would have been given.
fn post(cloud: &mut Cloud, op: Operation) -> Result<String, String> {
    let assignment = cloud.assignment(op)?;
    let task_id = assignment.task_id.clone();
    cloud.post_batch(&[(op.node, assignment)])?;
    Ok(task_id)
}

/// Submit one operation and take its answer through the port. Since S-97 there is no
/// per-task `wait` to call: the loop over polls belongs to `next_completion`, which
/// polls every outstanding task, so a one-task fleet exercises it through the port or
/// not at all. A wire error latches instead of returning, so tests that want the
/// message read `failure()`.
fn one(cloud: &mut Cloud, op: Operation) -> Settled {
    let ticket = cloud.submit(op);
    let (got, settled) = cloud.next_completion().expect("the only outstanding task");
    assert_eq!(got, ticket, "the answer named a task that was never submitted");
    settled
}

/// Method, path and body, all three from one submit.
///
/// S-115: the path is the queue's and the body is the QUEUE's `TaskAssignment`, not `/tasks`
/// and the push path's same-named type. `GET /tasks/poll` reads only the queue, so a push put
/// the task somewhere no container was looking. `device_id`/`operation` are the queue type's
/// field names for what the push type calls `client_id`/`task_type`; deserializing at all is
/// the check that they match. S-181 moved the path to `/tasks/submit/batch` and the body to an
/// array of that type; one operation is an array of one.
#[test]
fn one_operation_becomes_one_post_to_the_queue_naming_its_device() {
    let graph = facility(3, 6);
    let (url, queue) = stub("202 Accepted");
    let mut cloud = Cloud::new(url, "wf-7", &graph);
    let task_id = post(&mut cloud, op(11)).expect("the stub accepts");
    let request = only(queue);
    let head = format!("POST {BATCH_PATH} HTTP/1.1");
    assert!(request.starts_with(&head), "method and path: {request}");
    assert_eq!(batch_of(&request).len(), 1, "one operation is a batch of one");
    let sent = body_of(&request);
    assert_eq!(sent.task_id, task_id, "the caller must get the id the queue was given");
    assert_eq!(sent.workflow_id, "wf-7");
    assert_eq!(sent.device_id, "sim-device-12", "node 11 is the 12th device, 1-based");
    let expected = operation_name(graph.nodes[11].traits, false);
    assert_eq!(sent.operation, expected, "the operation field must carry node 11's own verb");
}

/// S-126: the verb is resolved per OPERATION, not once per node. One Single/Long
/// instrument is the measurement device and the incubator both, so the same node posted
/// twice must name two operations — and it is `Operation::measuring` that decides, not
/// anything the graph knows. `net/bridge`'s `KIND_OPS` advertises both on that device, so
/// capability matching accepts either.
#[test]
fn one_single_long_node_posts_read_or_incubate_by_the_visit() {
    let graph = facility(3, 6);
    let node = graph
        .nodes
        .iter()
        .position(|n| n.traits == crate::graph::MEASUREMENT_TRAITS)
        .expect("a 3x6 facility has a Single/Long instrument");
    for (measuring, want) in [(false, "incubate"), (true, "read")] {
        let (url, queue) = stub("202 Accepted");
        let mut cloud = Cloud::new(url, "wf-7", &graph);
        post(&mut cloud, Operation { measuring, ..op(node) }).expect("the stub accepts");
        let sent = body_of(&only(queue));
        assert_eq!(sent.operation, want, "node {node} with measuring={measuring}");
        assert_eq!(sent.device_id, format!("sim-device-{}", node + 1), "same instrument");
    }
}

/// The durations ride along in simulated minutes: the container runs for the time it
/// is told (S-38), so a payload without them would leave net inventing its own.
#[test]
fn the_payload_carries_the_hosts_durations() {
    let graph = facility(3, 6);
    let (url, queue) = stub("200 OK");
    let mut cloud = Cloud::new(url, "wf-1", &graph);
    post(&mut cloud, op(0)).expect("the stub accepts");
    let payload = body_of(&only(queue)).payload.expect("a payload");
    for key in ["\"duration_min\":30", "\"transit_min\":4.5", "\"earliest_start_min\":120"] {
        assert!(payload.contains(key), "{key} missing from {payload}");
    }
}

/// A node this facility does not have is refused by name. Falling back to device 1
/// would send the work of an unknown instrument to bench 0's storage.
#[test]
fn a_node_outside_the_facility_is_refused_naming_the_count() {
    let graph = facility(3, 6);
    let mut cloud = Cloud::new("http://127.0.0.1:1", "wf-1", &graph);
    let e = post(&mut cloud, op(18)).expect_err("18 is one past a 3x6 facility");
    assert!(e.contains("18") && e.contains("18 nodes"), "{e}");
    assert_eq!(cloud.submitted(), 0, "a refused operation is not a submitted one");
}

/// A queue that says no is an error naming the task, never a silent success — the run
/// would otherwise wait for a completion nothing is going to produce.
#[test]
fn a_refusing_queue_surfaces_its_status() {
    let graph = facility(3, 6);
    let (url, queue) = stub("503 Service Unavailable");
    let mut cloud = Cloud::new(url, "wf-2", &graph);
    let e = post(&mut cloud, op(3)).expect_err("503 is not an acceptance");
    let _ = queue.join();
    assert!(e.contains("503") && e.contains("wf-2-op1"), "{e}");
}

/// The host polls until the device says done, and the `Completion` carries the
/// DEVICE's timing: idle is the wait the fleet imposed (130 - 124.5), departure the
/// finish it reported. Predicting either would defeat the whole measurement.
#[test]
fn a_completed_task_becomes_a_completion_in_the_devices_timing() {
    let graph = facility(3, 6);
    let (url, queue) = serve(vec![accepted(), json_reply(RUNNING), json_reply(DONE)]);
    let mut cloud = Cloud::new(url, "wf-9", &graph).since(epoch(), 1.0);
    let done = stamps(one(&mut cloud, op(3)));
    let polls = queue.join().expect("stub thread");
    assert_eq!(polls.len(), 3, "one submit; running is not done, so the host asks again");
    assert!(polls[1].starts_with("GET /tasks/wf-9-op1/status HTTP/1.1"), "{}", polls[1]);
    assert_eq!(done, Completion { arrival: 124.5, departure: 160.0, idle: 5.5 });
}

/// A device whose whole window converts to BEFORE the dot arrived still reports the 30
/// minutes it worked. `departure` was `end.max(arrival)`, which made the visit zero length.
#[test]
fn a_window_that_lands_before_the_dot_arrived_keeps_the_duration_it_reported() {
    let graph = facility(3, 6);
    let (url, queue) = serve(vec![accepted(), json_reply(DONE)]);
    let mut cloud = Cloud::new(url, "wf-9", &graph).since(epoch(), 1.0);
    let late = Operation { earliest_start: 300.0, ..op(3) };
    let done = stamps(one(&mut cloud, late));
    let _ = queue.join();
    assert_eq!(done, Completion { arrival: 304.5, departure: 334.5, idle: 0.0 });
}

/// `time_factor` is a divisor, not a label: the same stamps at 2 ms per simulated
/// minute are half the minutes. A factor that failed to divide would make every
/// cloud timing incomparable with a local one.
#[test]
fn the_time_factor_scales_the_reported_stamps() {
    let graph = facility(3, 6);
    let (url, queue) = serve(vec![accepted(), json_reply(DONE)]);
    let mut cloud = Cloud::new(url, "wf-9", &graph).since(epoch(), 2.0);
    let at_origin = Operation {
        node: 3, from: 4, transit: 0.5, duration: 30.0, earliest_start: 0.0, experiment: 0,
        measuring: false,
    };
    let done = stamps(one(&mut cloud, at_origin));
    let _ = queue.join();
    assert_eq!(done, Completion { arrival: 0.5, departure: 80.0, idle: 64.5 });
}

/// A failure settles as a REFUSAL carrying the device's reason (S-62), not as a run
/// error and never as a `Completion` — a completion would report the dot as processed
/// by an instrument that refused it, and an error would end a run over a fleet that is
/// failing exactly as `FAIL_RATE` told it to.
#[test]
fn a_failed_task_settles_as_a_refusal_carrying_the_devices_reason() {
    let graph = facility(3, 6);
    let body = r#"{"task_id":"wf-9-op1","workflow_id":"wf-9","status":"failed",
        "error":"gripper jammed","started_at":null,"completed_at":null}"#;
    let (url, queue) = serve(vec![accepted(), json_reply(body)]);
    let mut cloud = Cloud::new(url, "wf-9", &graph).since(epoch(), 1.0);
    let settled = one(&mut cloud, op(3));
    let _ = queue.join();
    let Settled::Refused(why) = settled else { panic!("failed is not a visit") };
    assert!(why.contains("wf-9-op1") && why.contains("gripper jammed"), "{why}");
    assert!(cloud.failure().is_none(), "a refusal is not a wire error: {:?}", cloud.failure());
}

/// S-39: a device that never answers ends the WAIT in bounded time, naming it. Before
/// the timeout this looped forever, so one unresponsive container hung the whole run with
/// nothing said about which one.
///
/// It ends the wait, not the run (S-98): silence is that device's own refusal, so the
/// answer is `Refused` and `refused()` names the instrument for `paths/` to book down and
/// reroute around. A run that stopped because one of 216 containers went quiet would
/// report nothing about the other 215.
#[test]
fn a_task_that_never_settles_is_lost_in_bounded_time_naming_the_device() {
    let graph = facility(3, 6);
    let mut cloud = Cloud::new(never_answers(), "wf-9", &graph)
        .since(epoch(), 1.0)
        .patience(Duration::from_millis(80));
    let started = Instant::now();
    let settled = one(&mut cloud, op(3));
    let waited = started.elapsed();
    let Settled::Refused(why) = settled else { panic!("silence is not a visit: {settled:?}") };
    assert!(waited < Duration::from_secs(5), "{waited:?} is not a bounded wait");
    assert!(why.contains("sim-device-4"), "node 3 is the 4th device: {why}");
    assert!(why.contains("wf-9-op1"), "{why}");
    assert!(cloud.failure().is_none(), "a silent device ended the run: {:?}", cloud.failure());
    assert_eq!(cloud.refused(), Some(3), "the walk was not told which device went quiet");
}

/// A completion without stamps is an error, not minute 0: silently reading a missing
/// `started_at` as the epoch would report the operation as having waited its whole
/// arrival time and then finished instantly.
#[test]
fn a_completion_without_stamps_is_refused_by_field_name() {
    let graph = facility(3, 6);
    let body = r#"{"task_id":"wf-9-op1","workflow_id":"wf-9","status":"completed",
        "error":null,"started_at":null,"completed_at":null}"#;
    let (url, queue) = serve(vec![accepted(), json_reply(body)]);
    let mut cloud = Cloud::new(url, "wf-9", &graph).since(epoch(), 1.0);
    one(&mut cloud, op(3));
    let _ = queue.join();
    let e = cloud.failure().expect("no stamps is no timing").to_string();
    assert!(e.contains("started_at") && e.contains("wf-9-op1"), "{e}");
}

/// S-40's whole point: a fleet that answers slowly costs REAL time and changes NOTHING
/// in simulated minutes. The stub holds each reply back 40 ms, and the `Completion` is
/// byte-identical to the fast run's. Latency leaking into the timing would make
/// `sim_span` a function of network weather.
#[test]
fn a_slow_queue_changes_no_simulated_minute() {
    let graph = facility(3, 6);
    let (url, queue) = serve_after(Duration::from_millis(40), vec![accepted(), json_reply(DONE)]);
    let mut cloud = Cloud::new(url, "wf-9", &graph).since(epoch(), 1.0);
    let done = stamps(one(&mut cloud, op(3)));
    let _ = queue.join();
    assert_eq!(
        done,
        Completion { arrival: 124.5, departure: 160.0, idle: 5.5 },
        "the fleet's own stamps decide the minutes; the wait for them does not"
    );
}

/// One run's first submission, taken off the wire.
fn submission(workflow: &str, graph: &Graph) -> QueuedTask {
    let (url, queue) = stub("202 Accepted");
    let mut cloud = Cloud::new(url, workflow, graph);
    post(&mut cloud, op(11)).expect("the stub accepts");
    body_of(&only(queue))
}

/// S-138's root cause, pinned where it is created: `task_id` is `<workflow>-op<n>` over a counter
/// that restarts at 0, so two runs of one scheduler and seed submit BYTE-IDENTICAL ids — and
/// before this, nothing else in the submission differed either, which is why the store could not
/// tell attempt 2's row from attempt 1's. The 2 ms is the resolution: two transports built inside
/// one millisecond would agree, which no two runs of a fleet can be.
#[test]
fn two_runs_of_one_workflow_submit_the_same_ids_under_different_attempts() {
    let graph = facility(3, 6);
    let first = submission("wf-7", &graph);
    std::thread::sleep(Duration::from_millis(2));
    let second = submission("wf-7", &graph);
    assert_eq!(first.task_id, second.task_id, "the ids collide, which is the whole ticket");
    assert_ne!(first.attempt, second.attempt, "then nothing separates the two runs");
    assert!(first.attempt.unwrap() > 1_700_000_000_000, "epoch milliseconds: {first:?}");
}

/// And it is one number per RUN, not per task: `(task_id, attempt)` is the store's row identity
/// and `MAX(attempt)` is the run a read means, so every task of one run has to agree. A clock
/// read per submission would make every task its own run and the read answer one row.
#[test]
fn every_task_of_one_run_carries_the_same_attempt() {
    let graph = facility(3, 6);
    let (url, queue) = serve(vec![accepted(), accepted()]);
    let mut cloud = Cloud::new(url, "wf-7", &graph);
    post(&mut cloud, op(11)).expect("the stub accepts");
    post(&mut cloud, op(3)).expect("the stub accepts");
    let requests = queue.join().expect("the stub thread");
    let sent: Vec<QueuedTask> = requests.iter().map(|r| body_of(r)).collect();
    assert_ne!(sent[0].task_id, sent[1].task_id, "two tasks, two ids");
    assert_eq!(sent[0].attempt, sent[1].attempt, "one run, one attempt: {sent:?}");
}
