//! `Cloud`'s two HTTP calls and the conversions around them: building a task
//! (`defer`, `assignment`), posting a round (`post_batch`), and asking after one task
//! (`poll`, `status`, `settled`). Split out of `cloud/mod.rs` in rebuild slice 0 when the
//! move into `transport/cloud/` pushed that file past the length limit; every method
//! moved verbatim, and the private ones became `pub(super)` so `cloud`'s other children
//! (the port, the tests) still reach them. No behaviour changed.

use super::stamps::{completion, failed, operation_name, payload};
use super::{BATCH_PATH, Cloud, STATUS_PATH, TASKS_PATH};
use crate::transport::{Operation, Settled, device_id};
use reqwest::StatusCode;
use shared::models::workflow::status::{TaskResult, TaskStatus};
use shared::task_queue::TaskAssignment as QueuedTask;

impl Cloud {
    /// Build one operation's task and hold it back for the round (S-181); returns the `task_id`
    /// its completion arrives under (S-37). An unknown node is an error HERE, before anything is
    /// buffered: never a task for device 1, and never a round that fails at flush because of one.
    pub(super) fn defer(&mut self, op: Operation) -> Result<String, String> {
        let assignment = self.assignment(op)?;
        let task_id = assignment.task_id.clone();
        self.outbox.defer(op.node, assignment);
        Ok(task_id)
    }

    /// The buffered round as ONE request (S-181). The queue queues them in the order they
    /// appear, which is the order the walk submitted them, which is the host's schedule. One
    /// round trip carried all of them.
    pub(super) fn post_batch(&mut self, round: &[(usize, QueuedTask)]) -> Result<(), String> {
        let tasks: Vec<&QueuedTask> = round.iter().map(|(_, task)| task).collect();
        let url = format!("{}{BATCH_PATH}", self.server);
        let response = self.http.post(&url).json(&tasks).send();
        match response.map_err(|e| format!("{url}: {e}"))? {
            r if r.status().is_success() => Ok(()),
            r => Err(self.refused_batch(&url, &tasks, r.status())),
        }
    }

    /// A refused round names its size AND its first task: the size is what a reader needs to
    /// know how much work never reached the queue, and the id is what a stamps query takes.
    pub(super) fn refused_batch(&self, url: &str, tasks: &[&QueuedTask], status: StatusCode) -> String {
        let first = tasks.first().map_or("nothing", |t| t.task_id.as_str());
        format!("{url}: the queue refused a batch of {} from {first}: {status}", tasks.len())
    }

    /// One status check: the answer if the fleet has one, `None` if the task is still
    /// pending. No sleeping and no deadline, because `next_completion` polls MANY tasks
    /// per round (S-97) — the waiting cannot live inside one task's poll.
    pub(super) fn poll(&mut self, task_id: &str, op: Operation) -> Option<Result<Settled, String>> {
        match self.status(task_id) {
            Ok(report) => self.settled(&report, op),
            Err(e) => Some(Err(e)),
        }
    }

    /// `None` while the fleet is still working, so the poll loop stays one branch.
    /// A `Failed` report is `Ok(Refused)`, not `Err`: the device did what `FAIL_RATE`
    /// told it to, and the run continues through simtile's own reroute (S-62).
    pub(super) fn settled(&self, report: &TaskResult, op: Operation) -> Option<Result<Settled, String>> {
        match report.status {
            TaskStatus::Completed => {
                Some(completion(self.tuning.epoch, self.tuning.time_factor, report, op).map(Settled::Done))
            }
            TaskStatus::Failed => Some(Ok(Settled::Refused(failed(report)))),
            TaskStatus::Pending | TaskStatus::Running => None,
        }
    }

    pub(super) fn status(&mut self, task_id: &str) -> Result<TaskResult, String> {
        let url = format!("{}{TASKS_PATH}/{task_id}{STATUS_PATH}", self.server);
        let response = self.http.get(&url).send();
        let response = response.map_err(|e| format!("{url}: {e}"))?;
        if !response.status().is_success() {
            return Err(format!("{url}: the queue answered {}", response.status()));
        }
        response.json().map_err(|e| format!("{url}: not a TaskResult: {e}"))
    }

    pub(super) fn assignment(&mut self, op: Operation) -> Result<QueuedTask, String> {
        let traits = *self
            .traits
            .get(op.node)
            .ok_or_else(|| {
                format!("node {} is not in this facility's {} nodes", op.node, self.traits.len())
            })?;
        self.stats.submitted += 1;
        Ok(QueuedTask {
            task_id: format!("{}-op{}", self.workflow, self.stats.submitted),
            workflow_id: self.workflow.clone(),
            device_id: device_id(op.node),
            operation: operation_name(traits, op.measuring).to_string(),
            payload: Some(payload(&op)),
            // S-102c: the row's only link back to an experiment. `workflow_id` names
            // the RUN, and `task_id`'s suffix is a submit counter.
            experiment: Some(op.experiment),
            // S-138: which run of that workflow, since the two above cannot say. Every task
            // of one run carries the same value, which is what makes `(task_id, attempt)` a
            // row identity and `MAX(attempt)` the run a read means.
            attempt: Some(self.attempt),
            // S-157: WHICH POLICY ordered it, read at this instant. `workflow_id` names the
            // policy the fleet was deployed for, which a switched run outlives.
            policy: self.tuning.ranked_by.as_ref().map(|p| p.policy()),
        })
    }
}
