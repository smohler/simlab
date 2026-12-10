//! The task-status table: one `TaskStatusResult` per task id, behind an `RwLock`.
//!
//! Moved verbatim from `task_handler.rs` (S-81). Kept together because every method
//! here touches exactly one field and nothing else does.
//!
//! S-102b: each transition also writes a durable `Stamp`. The `RwLock<HashMap>` dies with
//! the process, so it answers `GET /tasks/{id}/status` during the run and nothing after it.
//! `device` and `op` arrive with the transitions that know them — submit and poll — and the
//! later two are keyed by task id alone, which the store's upsert COALESCEs so a thin write
//! never blanks a column that was correct.

use super::task_handler::TaskHandler;
use crate::logging::SERVICE;
use shared::models::workflow::status::{Stamp, TaskResult as TaskStatusResult, TaskStatus};

/// Everything a SUBMISSION knows and no later transition does, in one value. It was six
/// parameters until S-157 added the seventh and pushed the call past clippy's argument limit;
/// the columns are unchanged, and only the submission writes any of them.
#[derive(Debug, Clone, Default)]
pub struct Submitted {
    pub task_id: String,
    pub workflow_id: String,
    pub device: Option<String>,
    pub op: Option<String>,
    pub experiment: Option<usize>,
    pub attempt: Option<i64>,
    /// The scheduling policy that ordered the task (S-157), which the host names on the wire
    /// because a running fleet can be switched and `workflow_id` cannot say so.
    pub policy: Option<String>,
}

impl Submitted {
    /// The two columns every submission has; the tests fill in the rest.
    #[cfg(test)]
    pub fn new(task_id: String, workflow_id: String) -> Self {
        Self { task_id, workflow_id, ..Self::default() }
    }
}

fn completion(task_id: &str, workflow_id: &str, started: String, ended: String) -> Stamp {
    let mut stamp = Stamp::new(task_id, workflow_id, TaskStatus::Completed);
    stamp.started = Some(started);
    stamp.ended = Some(ended);
    stamp
}

impl TaskHandler {
    pub async fn get_task_status(&self, task_id: &str) -> Option<TaskStatusResult> {
        let statuses = self.task_statuses.read().await;
        statuses.get(task_id).cloned()
    }

    /// The workflow this server assigned `task_id` under, or `None` for an id it never handed
    /// out (S-147). Every endpoint that stamps a task's OUTCOME asks this first.
    ///
    /// `POST /tasks/<any-id>/complete` used to record any id at all: measured 2026-09-03, 1200
    /// POSTs carrying invented ids each answered `200 {"status":"recorded"}` and all 1200 landed
    /// in `stamps`, under the `"unknown"` workflow the callback path substituted for a task
    /// nothing had submitted. An archive that accepts rows no run accounts for cannot be read as
    /// a measurement of a run.
    ///
    /// `task_statuses` is the assigned set, and nothing else here is. Being in the QUEUE is the
    /// wrong test — `poll_task` REMOVES the task, so by the time a device reports on it, it never
    /// is. The queue's timing map is the wrong test too: `queue_time` takes its entry as it reads
    /// it, so a second report for one task and an id that was never submitted look identical
    /// there. This table is written before the device can learn of the task —
    /// `submit.rs::stamp_pending` before the queued task can be polled, and
    /// `poll.rs::record_hand_off` again before the poll answers — and nothing ever removes a row, so a miss means never assigned
    /// and not already finished. It also carries the workflow the submission named, which is the
    /// column a stamp has to join on.
    pub async fn assigned_workflow(&self, task_id: &str) -> Option<String> {
        self.get_task_status(task_id).await.map(|prior| prior.workflow_id)
    }

    /// A stamp that cannot be stored must not fail the task — the fleet's job is to run the
    /// lab, not to record it. But it is never silent: without this line a run against a
    /// volatile store looks identical to one that recorded everything.
    async fn persist(&self, stamp: Stamp) {
        if let Err(e) = self.client_manager.record_stamp(stamp).await {
            tracing::warn!(
                service = SERVICE,
                error = %e,
                "[{}] Task stamp not persisted: {}", SERVICE, e
            );
        }
    }

    /// The ONE transition that carries the attempt (S-138), because it is the one that
    /// CREATES the run's row: a submission is where a run announces itself, and the three
    /// transitions below it are keyed by task id alone and land on whatever attempt is
    /// already stored for that id. Which is right — a device reporting on a task is always
    /// reporting on its latest submission — and is why none of them grew a parameter.
    ///
    /// The policy (S-157) rides here for the same reason: it is a fact about who ORDERED the
    /// task, which only the submitter knows, and a device reporting on one never learns it.
    pub async fn set_task_pending(&self, sub: Submitted) {
        let Submitted { task_id, workflow_id, device, op, experiment, attempt, policy } = sub;
        let result = TaskStatusResult::pending(task_id.clone(), workflow_id.clone());
        self.task_statuses.write().await.insert(task_id.clone(), result);

        let mut stamp = Stamp::new(&task_id, &workflow_id, TaskStatus::Pending);
        stamp.submitted = Some(chrono::Utc::now().to_rfc3339());
        stamp.device = device;
        stamp.op = op;
        stamp.experiment = experiment;
        stamp.attempt = attempt;
        stamp.policy = policy;
        self.persist(stamp).await;
    }

    pub async fn set_task_running(
        &self,
        task_id: String,
        workflow_id: String,
        device: Option<String>,
        op: Option<String>,
        experiment: Option<usize>,
    ) {
        let now = chrono::Utc::now().to_rfc3339();
        let result = TaskStatusResult::running(task_id.clone(), workflow_id.clone(), now.clone());
        self.task_statuses.write().await.insert(task_id.clone(), result);

        let mut stamp = Stamp::new(&task_id, &workflow_id, TaskStatus::Running);
        stamp.started = Some(now);
        stamp.device = device;
        stamp.op = op;
        stamp.experiment = experiment;
        self.persist(stamp).await;
    }

    /// The start stamp belongs to the Running transition, so it is carried forward
    /// rather than re-read here: re-stamping made `completed_at - started_at` zero
    /// for every task, and that difference is the one number a host measuring the
    /// fleet reads back (`transport::Cloud::wait`).
    pub async fn set_task_completed(&self, task_id: String, workflow_id: String) {
        let now = chrono::Utc::now().to_rfc3339();
        // Read-then-write under ONE guard, as the original did: splitting it would let a
        // concurrent transition land between the read of `started_at` and the insert.
        let started = {
            let mut statuses = self.task_statuses.write().await;
            let started = statuses
                .get(&task_id)
                .and_then(|prior| prior.started_at.clone())
                .unwrap_or_else(|| now.clone());
            let done = TaskStatusResult::completed(
                task_id.clone(),
                workflow_id.clone(),
                started.clone(),
                now.clone(),
            );
            statuses.insert(task_id.clone(), done);
            started
        };
        self.persist(completion(&task_id, &workflow_id, started, now)).await;
    }

    pub async fn set_task_failed(&self, task_id: String, workflow_id: String, error: String) {
        let result = TaskStatusResult::failed(task_id.clone(), workflow_id.clone(), error);
        self.task_statuses.write().await.insert(task_id.clone(), result);

        let mut stamp = Stamp::new(&task_id, &workflow_id, TaskStatus::Failed);
        stamp.ended = Some(chrono::Utc::now().to_rfc3339());
        self.persist(stamp).await;
    }
}
