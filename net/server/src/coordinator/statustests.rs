//! S-102b: the four transitions write stamps, and the two that know the device say so.
//!
//! Its own file rather than `task_handler_test.rs` (216 LOC) because it needs a recording
//! `StateDatabase`, and the point of the recorder is to see WHICH columns each transition
//! carries — the live-fleet check proves the wire, this proves the wiring.

use super::client_manager::ClientManager;
use super::status::Submitted;
use super::task_handler::TaskHandler;
use shared::models::workflow::status::Stamp;
use shared::state_db::{ClientState, StateDatabase, StateDbResult};
use std::sync::{Arc, Mutex};

/// Records stamps and refuses to be interesting about `set_state`, which is
/// `InMemoryStateDatabase`'s business and is covered there.
#[derive(Default)]
struct Recorder {
    stamps: Mutex<Vec<Stamp>>,
}

#[async_trait::async_trait]
impl StateDatabase for Recorder {
    async fn put_stamp(&self, stamp: Stamp) -> StateDbResult<()> {
        self.stamps.lock().expect("not poisoned").push(stamp);
        Ok(())
    }

    async fn set_state(&self, _client_id: &str, _state: ClientState) -> StateDbResult<()> {
        Ok(())
    }
}

fn handler(recorder: Arc<Recorder>) -> TaskHandler {
    TaskHandler::new(Arc::new(ClientManager::new(recorder)))
}

fn recorded(recorder: &Recorder) -> Vec<Stamp> {
    recorder.stamps.lock().expect("not poisoned").clone()
}

/// The lifecycle a cloud run actually takes: submit knows device and operation, poll
/// confirms them, completion knows neither and must not claim to.
#[tokio::test]
async fn each_transition_stamps_the_columns_it_owns() {
    let recorder = Arc::new(Recorder::default());
    let handler = handler(recorder.clone());

    handler
        .set_task_pending(Submitted {
            device: Some("dev-3".into()),
            op: Some("transfer".into()),
            experiment: Some(9),
            attempt: Some(ATTEMPT),
            policy: Some("edf".into()),
            ..Submitted::new("t1".into(), "wf1".into())
        })
        .await;
    handler
        .set_task_running("t1".into(), "wf1".into(), Some("dev-3".into()), Some("transfer".into()), Some(9))
        .await;
    handler.set_task_completed("t1".into(), "wf1".into()).await;

    let stamps = recorded(&recorder);
    assert_eq!(stamps.len(), 3, "one stamp per transition: {stamps:?}");
    assert_eq!(stamps[0].device.as_deref(), Some("dev-3"), "submit knows the device");
    assert_eq!(stamps[0].op.as_deref(), Some("transfer"));
    assert_eq!(stamps[0].experiment, Some(9), "S-102c: submit knows the experiment too");
    assert_eq!(stamps[0].policy.as_deref(), Some("edf"), "S-157: and who ordered it");
    assert_eq!(stamps[1].policy, None, "a device reporting on a task never learns the policy");
    assert!(stamps[0].submitted.is_some(), "pending is when the task was submitted");
    assert!(stamps[1].started.is_some(), "running is when the device took it");
    assert_eq!(stamps[2].device, None, "completion is keyed by task id and knows no device");
    assert!(stamps[2].ended.is_some());
}

/// The run this host is on, in the epoch milliseconds `transport::Cloud` mints (S-138).
const ATTEMPT: i64 = 1_757_000_000_000;

/// S-138: the submission is the ONE transition that numbers the run, and the other three must
/// leave it unset rather than guess. `None` is what the store reads as "the attempt already on
/// this task"; a 0 or a fresh clock reading there would put a completion on a row no submission
/// created, which is a task that finished without ever having been asked for.
#[tokio::test]
async fn only_the_submission_names_the_run_and_the_rest_leave_it_alone() {
    let recorder = Arc::new(Recorder::default());
    let handler = handler(recorder.clone());

    handler
        .set_task_pending(Submitted {
            attempt: Some(ATTEMPT),
            ..Submitted::new("t1".into(), "wf1".into())
        })
        .await;
    handler.set_task_running("t1".into(), "wf1".into(), None, None, None).await;
    handler.set_task_completed("t1".into(), "wf1".into()).await;
    handler.set_task_failed("t2".into(), "wf1".into(), "device timeout".into()).await;

    let stamps = recorded(&recorder);
    assert_eq!(stamps[0].attempt, Some(ATTEMPT), "the submission carries it: {stamps:?}");
    for thin in &stamps[1..] {
        assert_eq!(thin.attempt, None, "{} must not number a run: {thin:?}", thin.status);
    }
}

/// Two runs of one config submit BYTE-IDENTICAL task ids — that is the bug S-138 exists for —
/// so the attempt is the only thing in the row that can tell the second from the first.
#[tokio::test]
async fn a_re_run_of_one_task_id_is_a_different_attempt() {
    let recorder = Arc::new(Recorder::default());
    let handler = handler(recorder.clone());

    for attempt in [ATTEMPT, ATTEMPT + 90_000] {
        handler
            .set_task_pending(Submitted {
                attempt: Some(attempt),
                ..Submitted::new("simtile-edf-11-op1".into(), "simtile-edf-11".into())
            })
            .await;
    }

    let stamps = recorded(&recorder);
    assert_eq!(stamps[0].task_id, stamps[1].task_id, "the ids collide, as the ticket says");
    assert_ne!(stamps[0].attempt, stamps[1].attempt, "then nothing separates the two runs");
}

/// The start stamp survives into the durable row, not just the in-memory table — that
/// difference is the one number a host measuring device execution reads back.
#[tokio::test]
async fn the_completed_stamp_carries_the_start_the_running_transition_wrote() {
    let recorder = Arc::new(Recorder::default());
    let handler = handler(recorder.clone());

    handler.set_task_running("t1".into(), "wf1".into(), Some("dev-1".into()), None, None).await;
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    handler.set_task_completed("t1".into(), "wf1".into()).await;

    let stamps = recorded(&recorder);
    assert_eq!(stamps[1].started, stamps[0].started, "completion re-read the clock");
    assert_ne!(stamps[1].ended, stamps[1].started, "a 5ms task reports zero duration");
}

/// A failed task is still a row: a run whose failures vanish reads as a shorter, cleaner
/// run than it was.
#[tokio::test]
async fn a_failure_is_stamped_too() {
    let recorder = Arc::new(Recorder::default());
    let handler = handler(recorder.clone());

    handler.set_task_failed("t1".into(), "wf1".into(), "device timeout".into()).await;

    let stamps = recorded(&recorder);
    assert_eq!(stamps.len(), 1);
    assert_eq!(stamps[0].status, "failed");
    assert!(stamps[0].ended.is_some(), "a failure ends at a known time");
}

/// S-147: an assignment is what makes a task reportable, and the submission's own workflow is the
/// answer — not a substitute. `None` for an id nothing assigned is what `/complete` and `/fail`
/// refuse on; a fallback string there is how 1200 invented ids reached the archive.
#[tokio::test]
async fn only_an_assigned_task_has_a_workflow_to_report_under() {
    let handler = handler(Arc::new(Recorder::default()));

    handler
        .set_task_pending(Submitted {
            attempt: Some(ATTEMPT),
            ..Submitted::new("t1".into(), "wf1".into())
        })
        .await;

    assert_eq!(handler.assigned_workflow("t1").await.as_deref(), Some("wf1"));
    assert_eq!(handler.assigned_workflow("s147-probe-1").await, None, "an invented id");
}
