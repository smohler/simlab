use crate::logging::SERVICE;
use shared::models::workflow::statedb::ClientState;
use shared::models::workflow::status::Stamp;
use shared::state_db::StateDatabase;
use std::sync::Arc;

pub type ClientResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub struct ClientManager {
    state_db: Arc<dyn StateDatabase>,
}

impl ClientManager {
    pub fn new(state_db: Arc<dyn StateDatabase>) -> Self {
        Self { state_db }
    }

    /// S-102b: the state database is the only durable store the server already holds, and the
    /// task-status table it complements dies with the process. Passthrough rather than a second
    /// handle on `TaskHandler`.
    pub async fn record_stamp(&self, stamp: Stamp) -> ClientResult<()> {
        self.state_db.put_stamp(stamp).await
    }

    pub async fn assign_task(&self, client_id: &str, task_id: &str) -> ClientResult<()> {
        tracing::debug!(
            service = SERVICE,
            client_id = %client_id,
            task_id = %task_id,
            "[{}] Assigning task {} to client {}", SERVICE, task_id, client_id
        );
        // RECEIVING, not PROCESSING (S-156). This is the hand-off: the device has been sent
        // the instruction and has not said it started. It reports PROCESSING itself when it
        // begins, so writing PROCESSING here claimed knowledge the server does not have —
        // and made the two states one, which is what the split exists to undo.
        self.state_db
            .set_state(client_id, ClientState::RECEIVING)
            .await?;
        Ok(())
    }

    // `mark_client_processing` and `mark_client_available` lived here, dead behind
    // `#[allow(dead_code)]`, and were deleted by S-156. Both were the device's job: it
    // reports PROCESSING when it starts and AVAILABLE when it finishes
    // (`net/client/src/connect.rs`). Keeping a second writer for the same row was the
    // hazard, not the cure — nothing would have reset a device this pair had promoted.
}
