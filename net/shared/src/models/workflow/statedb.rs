use crate::models::operation::Operation;
use crate::models::workflow::status::Stamp;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::error::Error as StdError;
use std::sync::Arc;
use tokio::sync::RwLock;

/// What one device is doing, as the lab state database holds it.
///
/// Three states and not two (S-156): "receiving instructions" is not "executing", so a
/// boolean available/busy column cannot answer the question this table exists for. There is
/// deliberately no `ONLINE` variant — no device is ever *in* it. Online is a liveness
/// question, and `crate::liveness` answers it: a row's presence says a device registered,
/// its heartbeat says the device is still there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientState {
    /// Idle: polling, holding no instruction.
    AVAILABLE,
    /// Handed an instruction, not yet executing it. A device that stays here has taken work
    /// and never started — the fault a two-state column reports as busy.
    RECEIVING,
    /// Executing. Named `PROCESSING` because that string is already in every `clients` row;
    /// renaming it would be a wire break for a synonym.
    PROCESSING,
}

impl ClientState {
    /// The stored column value, and the only place the strings live. They were once written
    /// out four times, which is how the parse ended up fail-open on one side and fail-closed
    /// on the other.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AVAILABLE => "AVAILABLE",
            Self::RECEIVING => "RECEIVING",
            Self::PROCESSING => "PROCESSING",
        }
    }

    /// `None` for anything else, so each caller states its own failure mode rather than
    /// inheriting one. `backends::rows::parse_state` chooses fail-open and says why.
    pub fn parse(value: &str) -> Option<Self> {
        [Self::AVAILABLE, Self::RECEIVING, Self::PROCESSING]
            .into_iter()
            .find(|state| state.as_str() == value)
    }
}

/// Device capabilities including type and supported operations
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceCapabilities {
    pub device_type: String,
    pub operations: Vec<Operation>,
}

impl DeviceCapabilities {
    pub fn new(device_type: String, operations: Vec<Operation>) -> Self {
        Self {
            device_type,
            operations,
        }
    }
}

pub type StateDbResult<T> = Result<T, Box<dyn StdError + Send + Sync>>;

/// What the queue server writes to the lab state database: a device's state at hand-off
/// (`ClientManager::assign_task`) and each task's stamp. Registration, capabilities and the
/// reads were here too, with no caller in the fleet; a device registers itself over HTTP
/// (`net/client/src/registry.rs`), and nothing reads state back.
#[async_trait::async_trait]
pub trait StateDatabase: Send + Sync {
    async fn set_state(&self, client_id: &str, state: ClientState) -> StateDbResult<()>;

    /// Record or update one task's stamp (S-102b). Refusal, not a no-op: only a store that
    /// outlives the containers can hold these, and an `Ok(())` that dropped the row would
    /// leave the caller unable to tell a recorded run from a lost one.
    async fn put_stamp(&self, _stamp: Stamp) -> StateDbResult<()> {
        Err(NO_STAMPS.into())
    }
}

const NO_STAMPS: &str = "this state database does not persist stamps; a remote DATABASE_URL \
     pointing at a BACKEND=postgres service does";

/// The queue server's store when no `DATABASE_URL` is set. `set_state` UPSERTS, as the
/// database service does (`net/database`'s `UPSERT_CLIENT`): with registration gone from
/// this trait nothing could create a row, so a refusal for an unknown client would refuse
/// every hand-off.
#[derive(Clone)]
pub struct InMemoryStateDatabase {
    states: Arc<RwLock<HashMap<String, ClientState>>>,
}

impl InMemoryStateDatabase {
    pub fn new() -> Self {
        Self {
            states: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// The state last written for `client_id`. Not part of the trait (no production path
    /// reads state back); it is how a test observes `set_state`.
    pub async fn state_of(&self, client_id: &str) -> Option<ClientState> {
        self.states.read().await.get(client_id).copied()
    }
}

impl Default for InMemoryStateDatabase {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl StateDatabase for InMemoryStateDatabase {
    async fn set_state(&self, client_id: &str, state: ClientState) -> StateDbResult<()> {
        let mut states = self.states.write().await;
        states.insert(client_id.to_string(), state);
        Ok(())
    }
}

#[cfg(test)]
#[path = "statedbtest.rs"]
mod statedbtest;
