use crate::executor::{Assignment, StateReporter, TaskRunner};
use crate::heartbeat;
use crate::logging::{SERVICE, TASK_COMPLETED, TASK_RECEIVED, TASK_REJECTED};
use crate::metrics::ClientMetrics;
use crate::pool::Device;
use crate::registry::register_until_ok;
use crate::simulation::DisconnectSimulation;
use crate::validator::DeviceValidator;
use shared::messages::{MessageEnvelope, WorkflowMessage};
use shared::state_db::ClientState;
use shared::{ClientCommunication, Message};
use std::ops::ControlFlow;
use std::sync::atomic::Ordering;
use tracing::error;

pub(crate) type BoxError = Box<dyn std::error::Error>;

/// `Break` ends the client session with that result; `Continue` polls again.
type Outcome = ControlFlow<Result<(), BoxError>>;

/// Test-mode knobs plus the shared metrics handle, threaded through a session.
#[derive(Clone)]
pub(crate) struct RunOptions {
    pub(crate) test_mode: bool,
    pub(crate) max_tasks: Option<usize>,
    pub(crate) metrics: ClientMetrics,
}

pub(crate) async fn connect_and_run(
    device: &Device,
    transport: impl ClientCommunication,
    addr: &str,
    options: RunOptions,
) -> Result<(), BoxError> {
    transport
        .connect(addr, device.id.clone())
        .await
        .map_err(|e| -> BoxError { e })?;

    // Blocks until both registration calls succeed, so no session (and no heartbeat, and so
    // no Ready pod) exists for a device the scheduler cannot see.
    register_until_ok(device).await;

    // S-155: beside, not inside — `receive` polls in its own loop, so an idle device would
    // never reach a heartbeat written into the session.
    let busy = heartbeat::Busy::default();
    let mut session = Session::new(&transport, device, options, busy.clone());
    heartbeat::beside(&transport, &device.id, &device.heartbeat, &busy, session.run()).await
}

struct Session<'a, T: ClientCommunication> {
    transport: &'a T,
    client_id: &'a str,
    metrics: ClientMetrics,
    options: RunOptions,
    task_runner: TaskRunner,
    state_reporter: StateReporter,
    device_validator: DeviceValidator,
    disconnect_sim: DisconnectSimulation,
    tasks_completed: usize,
    busy: heartbeat::Busy,
}

impl<'a, T: ClientCommunication> Session<'a, T> {
    fn new(transport: &'a T, device: &'a Device, options: RunOptions, busy: heartbeat::Busy) -> Self {
        Self {
            transport,
            client_id: &device.id,
            metrics: options.metrics.clone(),
            options,
            task_runner: TaskRunner::new(device.seed),
            state_reporter: StateReporter::new(),
            device_validator: DeviceValidator::new(device.id.clone(), device.operations.as_deref()),
            disconnect_sim: DisconnectSimulation::new(),
            tasks_completed: 0usize,
            busy,
        }
    }

    async fn run(&mut self) -> Result<(), BoxError> {
        loop {
            if let ControlFlow::Break(result) = self.tick().await {
                return result;
            }
        }
    }

    async fn tick(&mut self) -> Outcome {
        if let Err(e) = self.disconnect_sim.check_and_maybe_disconnect(self.client_id, 0.15).await {
            self.metrics.disconnects.fetch_add(1, Ordering::Relaxed);
            return ControlFlow::Break(Err(e));
        }

        self.receive().await
    }

    async fn receive(&mut self) -> Outcome {
        match self.transport.receive().await {
            Ok(message) => match Assignment::from_message(message) {
                Some(task) => self.assigned(task).await,
                None => ControlFlow::Continue(()),
            },
            Err(e) => self.transport_error(&e),
        }
    }

    fn transport_error(&self, e: &dyn std::fmt::Display) -> Outcome {
        error!(client_id = %self.client_id, error = %e, "Transport error");
        ControlFlow::Break(Err(format!("Transport error: {}", e).into()))
    }

    async fn assigned(&mut self, task: Assignment) -> Outcome {
        self.metrics
            .messages_received
            .fetch_add(1, Ordering::Relaxed);
        self.log_received(&task);
        // S-156: the instruction is in hand and nothing has started. Reported before the
        // validation below, so a device that rejects everything is still visibly reached.
        self.say(ClientState::RECEIVING).await;

        if !self.device_validator.can_execute(&task.task_type) {
            self.reject(&task.task_id, &task.task_type).await;
            // A rejection ends the task, so it has to end the state too — without this the
            // device sits RECEIVING until its next assignment, reading as work in progress.
            self.say(ClientState::AVAILABLE).await;
            return ControlFlow::Continue(());
        }

        self.say(ClientState::PROCESSING).await;
        self.execute(task).await
    }

    /// One place for "tell the state service, and carry on if it will not listen". A device
    /// that cannot report is still a working device; ending the session here would turn a
    /// reporting outage into a lab outage.
    async fn say(&self, state: ClientState) {
        if let Err(e) = self.report(state).await {
            error!(client_id = %self.client_id, state = ?state, error = %e, "Report failed");
        }
    }

    /// Sends a failure result back to the server for an unsupported operation.
    async fn reject(&self, task_id: &str, task_type: &str) {
        let error_msg = self.device_validator.get_error_message(task_type);
        self.log_rejected(task_id, task_type, &error_msg);

        let result = WorkflowMessage::task_result(task_id.to_string(), false, Some(error_msg));
        let msg: Message = MessageEnvelope::Workflow(result).into();

        if let Err(e) = self.transport.send(msg).await {
            error!(client_id = %self.client_id, error = %e, "Failed to send rejection");
        } else {
            self.metrics.messages_sent.fetch_add(1, Ordering::Relaxed);
        }
    }

    async fn report(&self, state: ClientState) -> Result<(), BoxError> {
        self.state_reporter
            .report_state(self.transport, self.client_id, state)
            .await
    }

    async fn execute(&mut self, task: Assignment) -> Outcome {
        match self.run_task(task).await {
            Ok(_) => self.completed().await,
            Err(e) => {
                error!(client_id = %self.client_id, error = %e, "Task execution failed");
                ControlFlow::Break(Err(e))
            }
        }
    }

    /// Busy (`heartbeat::Busy`) for the task and its downtime, which sleep outside `receive`.
    async fn run_task(&self, task: Assignment) -> Result<(), BoxError> {
        let _busy = self.busy.hold();
        self.task_runner.execute_task(self.transport, self.client_id, task).await
    }

    async fn completed(&mut self) -> Outcome {
        self.metrics.messages_sent.fetch_add(1, Ordering::Relaxed);
        self.tasks_completed += 1;

        if self.options.test_mode
            && let Some(max) = self.options.max_tasks
            && self.tasks_completed >= max
        {
            self.log_max_tasks();
            return ControlFlow::Break(Ok(()));
        }

        self.say(ClientState::AVAILABLE).await;
        ControlFlow::Continue(())
    }

    fn log_received(&self, task: &Assignment) {
        tracing::info!(
            service = SERVICE,
            client_id = %self.client_id,
            task_id = %task.task_id,
            workflow_id = %task.workflow_id,
            operation = %task.task_type,
            priority = %task.priority,
            "{} [{}] Task received: {} (priority: {})",
            TASK_RECEIVED, SERVICE, task.task_type, task.priority
        );
    }

    fn log_rejected(&self, task_id: &str, task_type: &str, error_msg: &str) {
        tracing::warn!(
            service = SERVICE,
            client_id = %self.client_id,
            task_id = %task_id,
            operation = %task_type,
            reason = %error_msg,
            "{} [{}] Task rejected - incompatible operation: {}",
            TASK_REJECTED, SERVICE, task_type
        );
    }

    fn log_max_tasks(&self) {
        tracing::info!(
            service = SERVICE,
            client_id = %self.client_id,
            tasks_completed = %self.tasks_completed,
            "{} [{}] TEST MODE: Reached max tasks ({}), exiting",
            TASK_COMPLETED, SERVICE, self.tasks_completed
        );
    }
}
