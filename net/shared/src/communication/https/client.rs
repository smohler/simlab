use super::poll::PollClock;
use super::state::StateLink;
use crate::liveness::PollStatus;
use crate::support::config::defaults::DEFAULT_POLL_INTERVAL_MS;
use crate::{ClientCommunication, CommunicationResult, Message};
use async_trait::async_trait;
use reqwest::Client;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use tokio::time::sleep;

/// The host's name for the poll interval, matching `netbridge`'s `POLL_INTERVAL_ENV` and
/// the env key the fleet manifest writes into every device pod.
pub const POLL_INTERVAL_ENV: &str = "POLL_INTERVAL_MS";

/// HTTPS client communication implementation
///
/// This handles client-side communication with the server via HTTPS.
/// The client polls for tasks and submits results through REST endpoints.
pub struct HttpsClientCommunication {
    server_url: Arc<Mutex<String>>,
    client_id: Arc<Mutex<Option<String>>>,
    poll_url: Arc<Mutex<String>>, // Cached poll URL
    poll_interval: Duration,
    client: Client,
    connected: Arc<Mutex<bool>>,
    /// When this client's poll loop last turned (S-155). See `poll.rs`.
    last_poll: PollClock,
    /// Where a `StateUpdate` goes (S-156). See `state.rs`.
    state: StateLink,
}

impl Default for HttpsClientCommunication {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpsClientCommunication {
    pub fn new() -> Self {
        Self {
            server_url: Arc::new(Mutex::new(String::new())),
            client_id: Arc::new(Mutex::new(None)),
            poll_url: Arc::new(Mutex::new(String::new())),
            poll_interval: Duration::from_millis(Self::poll_interval_ms()),
            client: Client::new(),
            connected: Arc::new(Mutex::new(false)),
            last_poll: PollClock::new(),
            state: StateLink::from_env(),
        }
    }

    /// Milliseconds between polls, from `POLL_INTERVAL_MS` (S-119). The host sets it on
    /// every generated client service because the wait is not free on the other side: the
    /// simulator divides it by its own `TIME_FACTOR` and pays it as idle time per
    /// operation, so at factor 1 this interval was 1000 simulated minutes of nothing.
    /// Unparseable or absent means the old hardcoded 1000.
    fn poll_interval_ms() -> u64 {
        Self::parse_poll_interval(std::env::var(POLL_INTERVAL_ENV).ok().as_deref())
    }

    /// Split from the env read so the rule is testable without setting a process-global
    /// (and, since edition 2024, an `unsafe`) variable. Zero is refused with everything
    /// else: a device polling on a zero interval is a busy loop against the queue.
    fn parse_poll_interval(value: Option<&str>) -> u64 {
        value
            .and_then(|v| v.trim().parse().ok())
            .filter(|&ms| ms > 0)
            .unwrap_or(DEFAULT_POLL_INTERVAL_MS)
    }

    /// Read a string field off a task object, defaulting to `""` when absent
    fn task_field(task: &serde_json::Value, key: &str) -> String {
        task.get(key)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    }

    fn parse_task_from_response(json: &serde_json::Value) -> Option<Message> {
        if json.get("status").and_then(|s| s.as_str()) == Some("task_assigned")
            && let Some(task) = json.get("task")
        {
            let priority = task.get("priority").and_then(|v| v.as_u64()).unwrap_or(5) as u8;

            return Some(Message::TaskAssignment {
                task_id: Self::task_field(task, "task_id"),
                workflow_id: Self::task_field(task, "workflow_id"),
                task_type: Self::task_field(task, "operation"),
                priority,
                // S-116: forwarded, not dropped. Discarding it made every queued task
                // execute in ~0.5 ms whatever the host assigned.
                payload: task.get("payload").and_then(|v| v.as_str()).map(str::to_string),
            });
        }
        None
    }

    fn build_task_result_endpoint(
        server_url: &str,
        task_id: &str,
        device_id: &str,
        success: bool,
        error: Option<String>,
    ) -> (String, serde_json::Value) {
        if success {
            (
                format!("{}/tasks/{}/complete", server_url, task_id),
                serde_json::json!({"device_id": device_id}),
            )
        } else {
            (
                format!("{}/tasks/{}/fail", server_url, task_id),
                serde_json::json!({
                    "device_id": device_id,
                    "reason": error.unwrap_or_else(|| "Unknown error".to_string())
                }),
            )
        }
    }

    /// Normalize `host:port` (or an already-qualified URL) into a base URL
    fn normalize_server_url(addr: &str) -> String {
        // addr might be like "server:8080" or "http://server:8080"
        if addr.starts_with("http://") || addr.starts_with("https://") {
            addr.to_string()
        } else {
            format!("http://{}", addr)
        }
    }

    fn log_connecting(addr: &str, client_id: &str) {
        tracing::debug!(
            service = "SHARED_HTTP_CLIENT",
            addr = %addr,
            client_id = %client_id,
            "HTTP client connecting to {}",
            addr
        );
    }

    fn log_connected(client_id: &str, server_url: &str) {
        tracing::debug!(
            service = "SHARED_HTTP_CLIENT",
            client_id = %client_id,
            server_url = %server_url,
            "HTTP client connection established"
        );
    }

    /// Issue one poll request and decode its JSON body
    async fn poll_once(&self) -> CommunicationResult<serde_json::Value> {
        let url = self.poll_url.lock().await.clone();
        let response = self.client.get(&url).send().await?;
        let status = response.status();
        if !status.is_success() {
            return Err(format!("Failed to poll for task: {}", status).into());
        }
        Ok(response.json().await?)
    }

    /// Report a finished task, mapping a non-2xx response into an error
    async fn submit_task_result(
        &self,
        server_url: &str,
        device_id: &str,
        task_id: &str,
        success: bool,
        error: Option<String>,
    ) -> CommunicationResult<()> {
        let (endpoint, payload) =
            Self::build_task_result_endpoint(server_url, task_id, device_id, success, error);
        let response = self.client.post(&endpoint).json(&payload).send().await?;
        if response.status().is_success() {
            Ok(())
        } else {
            Err(format!("Failed to submit result: {}", response.status()).into())
        }
    }
}

#[async_trait]
impl ClientCommunication for HttpsClientCommunication {
    async fn connect(&self, addr: &str, client_id: String) -> CommunicationResult<()> {
        Self::log_connecting(addr, &client_id);
        let server_url = Self::normalize_server_url(addr);

        // Store server URL and client ID
        *self.server_url.lock().await = server_url.clone();
        *self.client_id.lock().await = Some(client_id.clone());

        // Pre-format and cache the poll URL (performance optimization)
        let poll_url = format!("{}/tasks/poll?device_id={}", server_url, client_id);
        *self.poll_url.lock().await = poll_url;

        *self.connected.lock().await = true;

        Self::log_connected(&client_id, &server_url);
        Ok(())
    }

    async fn receive(&self) -> CommunicationResult<Message> {
        loop {
            // S-155: THE poll site. This loop is inside `receive`, so an idle device never
            // returns to its caller and nothing above here runs between polls — a heartbeat
            // written anywhere else would fire once per task, never once per poll.
            self.last_poll.note();
            let json = self.poll_once().await?;
            if let Some(msg) = Self::parse_task_from_response(&json) {
                return Ok(msg);
            }
            // Either `status: no_tasks` or a body that carried no assignment;
            // both cases back off and poll again.
            sleep(self.poll_interval).await;
        }
    }

    async fn send(&self, message: Message) -> CommunicationResult<()> {
        let server_url = self.server_url.lock().await.clone();
        let client_id_lock = self.client_id.lock().await;
        let device_id = client_id_lock.as_ref().ok_or("Not connected")?.clone();
        drop(client_id_lock);

        match message {
            Message::TaskResult {
                task_id,
                success,
                error,
            } => {
                self.submit_task_result(&server_url, &device_id, &task_id, success, error)
                    .await
            }
            // S-156: this arm used to fall into the catch-all, so a device's own report of
            // what it was doing was acknowledged and discarded. `client_id` is ignored in
            // favour of the connected identity: a device may only speak for itself.
            Message::StateUpdate { state, .. } => {
                self.state.report(&device_id, state).await.map_err(|e| e.to_string().into())
            }
            // Every remaining variant is a no-op over HTTP.
            _ => Ok(()),
        }
    }

    fn is_connected(&self) -> bool {
        // For now return true - can't async check here
        true
    }

    /// This transport polls, so it answers.
    fn poll_status(&self) -> Option<PollStatus> {
        Some(self.last_poll.status(self.poll_interval))
    }
}

#[cfg(test)]
#[path = "clienttest.rs"]
mod clienttest;
