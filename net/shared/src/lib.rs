use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::error::Error as StdError;

pub mod communication;
pub mod db_client;
pub mod liveness;
pub mod models;
pub mod support;

// Re-export commonly used modules for backward compatibility.
// `messages`, `task_queue`, `config` and `utils` live under `communication/` and
// `support/` to keep `shared/src/` within the subfolder limit; these re-exports
// keep every `shared::<name>::` path they had before the move.
pub use communication::{messages, task_queue};
pub use models::workflow::statedb as state_db; // Backward compatibility
pub use support::utils::logging;
pub use support::{config, utils};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum Message {
    StateUpdate {
        client_id: String,
        state: crate::models::workflow::statedb::ClientState,
    },
    TaskAssignment {
        task_id: String,
        workflow_id: String,
        task_type: String,
        priority: u8,
        /// What the assigner told the device about the work — durations, above all.
        /// A slot of its own since S-116: it used to ride in `task_type`, which is also
        /// what `DeviceValidator::can_execute` gates on, so the queue path could carry
        /// the operation name or the assignment JSON but never both. Whichever it
        /// dropped was silent: an unnamed operation, or an operation with no duration
        /// that the device executed in half a millisecond.
        payload: Option<String>,
    },
    TaskResult {
        task_id: String,
        success: bool,
        error: Option<String>,
    },
}

pub type CommunicationResult<T> = Result<T, Box<dyn StdError + Send + Sync>>;

/// Client-side communication handler
#[async_trait]
pub trait ClientCommunication: Send + Sync {
    /// Connect to the server
    async fn connect(&self, addr: &str, client_id: String) -> CommunicationResult<()>;

    /// Receive a message from the server
    async fn receive(&self) -> CommunicationResult<Message>;

    /// Send a message to the server
    async fn send(&self, message: Message) -> CommunicationResult<()>;

    /// Check if connected
    fn is_connected(&self) -> bool;

    /// What this transport can say about its own polling (S-155). `None` by default,
    /// because a transport that does not poll has nothing to report and inventing a value
    /// would prove the PROCESS is up while saying nothing about the work loop — which is
    /// the only failure a device's own liveness report exists to catch.
    ///
    /// Must be answered by the loop that polls, not by whatever asks. That is why it lives
    /// on the transport: the reporter beside a stuck loop cannot fake it.
    fn poll_status(&self) -> Option<liveness::PollStatus> {
        None
    }
}
