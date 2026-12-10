//! What a device does with an assigned task: execute it for the time the host assigned,
//! roll for an injected failure, report the result, and — since S-58 — stay out of service
//! for the downtime the host booked.
//!
//! The draw itself lives in `failure.rs` and the two clock conversions in `duration.rs`;
//! both were moved out when this file crossed the file-length limit.

use crate::logging::{SERVICE, TASK_COMPLETED, TASK_EXECUTING, TASK_FAILED};
use shared::messages::{MessageEnvelope, WorkflowMessage};
use shared::{ClientCommunication, Message};
use super::duration::{downtime_window, real_delay, time_factor};
use super::failure::Injector;
use std::time::Duration;
use tokio::time::sleep;

/// The five fields of `Message::TaskAssignment`, carried as one value instead of five
/// parameters through `connect.rs` and into `execute_task`. `task_type` and `payload` are
/// separate slots on purpose (S-116): the first names the operation `DeviceValidator`
/// gates on, the second says how long it takes.
pub struct Assignment {
    pub task_id: String,
    pub workflow_id: String,
    pub task_type: String,
    pub priority: u8,
    pub payload: Option<String>,
}

impl Assignment {
    /// `None` for every message that is not an assignment — the poll loop's "nothing to
    /// do here" case.
    pub fn from_message(message: Message) -> Option<Self> {
        let Message::TaskAssignment { task_id, workflow_id, task_type, priority, payload } = message
        else {
            return None;
        };
        Some(Self { task_id, workflow_id, task_type, priority, payload })
    }
}

pub struct TaskRunner {
    pub(super) failures: Injector,
    /// How long a failed device stays out of service, from `DOWNTIME` (S-57) at this
    /// container's own `TIME_FACTOR`. `None` when the fleet was brought up without one,
    /// which is the behaviour every fleet had: straight back into service.
    pub(super) downtime: Option<Duration>,
    /// Real milliseconds per simulated minute, read ONCE at spin-up (S-159). It used to be
    /// read from `TIME_FACTOR` inside every `execute_task`, which made the ambient variable a
    /// per-task input to a value the fleet manifest bakes into the container and cannot
    /// change mid-run — and made the tests of this file write it, so their siblings' own
    /// `TaskRunner::new()` read whatever had been left behind. `downtime` above was already
    /// captured once from the same factor.
    pub(super) factor: f64,
}

impl TaskRunner {
    /// `seed` is this device's own failure stream (`None` = entropy); everything else here is
    /// fleet-wide and read from the env.
    pub fn new(seed: Option<u64>) -> Self {
        let failures = Injector::seeded(seed);
        let rates = failures.rates();
        tracing::debug!(
            service = SERVICE,
            failure_rate = format!("{:.1}%", rates.failure_rate * 100.0),
            disconnect_rate = format!("{:.1}%", rates.disconnect_rate * 100.0),
            timeout_rate = format!("{:.1}%", rates.timeout_rate * 100.0),
            "TaskRunner initialized with failure config"
        );
        let factor = time_factor();
        Self { failures, downtime: downtime_window(factor), factor }
    }

    fn log_execution_start(client_id: &str, task: &Assignment) {
        tracing::info!(
            service = SERVICE,
            client_id = %client_id,
            task_id = %task.task_id,
            workflow_id = %task.workflow_id,
            operation = %task.task_type,
            priority = task.priority,
            "{} [{}] Executing task: {} (priority: {})",
            TASK_EXECUTING, SERVICE, task.task_type, task.priority
        );
    }

    /// Execute for the duration the HOST assigned, never one drawn here. It used to
    /// be `rng.gen_range(3..=15)` seconds, which made the device the source of its own
    /// timing: a run configured with 2-minute liquid handling steps executed 3-15
    /// second ones, so no distributed timing could be compared with the in-process
    /// run it is supposed to reproduce. Durations belong to `distributions.rs`.
    ///
    /// A task carrying no `duration_min` executes nothing rather than a guess.
    async fn execute_assigned_work(&self, client_id: &str, task_id: &str, assignment: &str) {
        let delay = real_delay(assignment, self.factor);
        Self::log_assignment(client_id, task_id, assignment, delay);
        if let Some(delay) = delay {
            sleep(delay).await;
        }
    }

    /// One line either way, so the "no work" case is as visible in the log as the
    /// executed one: a task that silently did nothing is the hard failure to spot.
    fn log_assignment(client_id: &str, task_id: &str, assignment: &str, delay: Option<Duration>) {
        let what = match delay {
            Some(d) => format!("Task processing ({} ms as assigned)", d.as_millis()),
            None => "No duration_min assigned; executing no work".to_string(),
        };
        tracing::debug!(
            service = SERVICE,
            client_id = %client_id,
            task_id = %task_id,
            assignment = %assignment,
            delay_ms = delay.map(|d| d.as_millis()).unwrap_or(0),
            "{} [{}] {}",
            TASK_EXECUTING, SERVICE, what
        );
    }

    /// A failed device is out of service for the window the host booked on its own
    /// calendar (`visit.rs:48`). Slept AFTER the failure is reported, never before: the
    /// report is what the host reroutes on, and delaying it would inflate the discovery
    /// cost this transport exists to measure.
    async fn stay_down(&self, client_id: &str, task_id: &str) {
        let Some(window) = self.downtime else { return };
        tracing::warn!(
            service = SERVICE,
            client_id = %client_id,
            task_id = %task_id,
            downtime_ms = window.as_millis(),
            "Device out of service after failure"
        );
        sleep(window).await;
    }

    async fn send_task_result(
        transport: &impl ClientCommunication,
        client_id: &str,
        task_id: &str,
        success: bool,
        error_message: Option<String>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let workflow_result =
            WorkflowMessage::task_result(task_id.to_string(), success, error_message.clone());
        let result: Message = MessageEnvelope::Workflow(workflow_result).into();

        match transport.send(result).await {
            Ok(_) => {
                Self::log_sent(client_id, task_id, success, &error_message);
                Ok(())
            }
            Err(e) => {
                Self::log_send_error(client_id, task_id, &e);
                Err(e)
            }
        }
    }

    fn log_sent(client_id: &str, task_id: &str, success: bool, error_message: &Option<String>) {
        if success {
            Self::log_success(client_id, task_id);
        } else {
            Self::log_failed(client_id, task_id, error_message);
        }
    }

    fn log_success(client_id: &str, task_id: &str) {
        tracing::info!(
            service = SERVICE,
            client_id = %client_id,
            task_id = %task_id,
            "{} [{}] Task completed successfully",
            TASK_COMPLETED, SERVICE
        );
    }

    fn log_failed(client_id: &str, task_id: &str, error_message: &Option<String>) {
        tracing::error!(
            service = SERVICE,
            client_id = %client_id,
            task_id = %task_id,
            error = ?error_message,
            "{} [{}] Task failed: {:?}",
            TASK_FAILED, SERVICE, error_message
        );
    }

    fn log_send_error(client_id: &str, task_id: &str, e: &dyn std::fmt::Display) {
        tracing::error!(
            service = SERVICE,
            client_id = %client_id,
            task_id = %task_id,
            error = %e,
            "{} [{}] Failed to send task result: {}",
            TASK_FAILED, SERVICE, e
        );
    }

    pub async fn execute_task(
        &self,
        transport: &impl ClientCommunication,
        client_id: &str,
        task: Assignment,
    ) -> Result<(), Box<dyn std::error::Error>> {
        Self::log_execution_start(client_id, &task);
        // The queue path carries the assignment in `payload` and the operation name in
        // `task_type` (S-116). The push path has no `payload` and puts the assignment in
        // `task_type` itself, so falling back to it is that path, not a guess.
        let work = task.payload.unwrap_or(task.task_type);
        let id = task.task_id;
        self.execute_assigned_work(client_id, &id, &work).await;

        // Check for simulated failures
        let Some(error_msg) = self.failures.check() else {
            return Self::send_task_result(transport, client_id, &id, true, None).await;
        };
        let sent =
            Self::send_task_result(transport, client_id, &id, false, Some(error_msg)).await;
        self.stay_down(client_id, &id).await;
        sent
    }
}

/// An unseeded runner, the same as `new(None)`.
impl Default for TaskRunner {
    fn default() -> Self {
        Self::new(None)
    }
}
