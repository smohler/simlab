use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use shared::liveness::DeviceBeat;
#[cfg(test)]
use shared::models::operation::Operation;
use shared::state_db::{ClientState, DeviceCapabilities};

pub type DbResult<T> = Result<T, DbError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbError {
    pub message: String,
}

impl std::fmt::Display for DbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for DbError {}

impl From<String> for DbError {
    fn from(s: String) -> Self {
        DbError { message: s }
    }
}

impl From<&str> for DbError {
    fn from(s: &str) -> Self {
        DbError {
            message: s.to_string(),
        }
    }
}

/// Re-exported, not defined here (S-102b): the server writes stamps through
/// `shared::state_db::StateDatabase` and this service stores them, so one definition in
/// `shared` is what keeps the two ends of the wire from drifting.
pub use shared::models::workflow::status::Stamp;

/// Refusal, not a no-op. A default that accepted a stamp and dropped it is the S-100 defect
/// exactly: invisible at the API, so a caller cannot tell a durable store from a volatile one.
const NO_STAMPS: &str = "this backend does not persist stamps; set BACKEND=postgres";

/// Same refusal for the same reason (S-155). Louder here than for stamps, if anything: a
/// liveness store that silently accepted reports would answer "no devices are stuck" by
/// having no devices at all.
const NO_BEATS: &str = "this backend does not persist heartbeats; set BACKEND=postgres";

/// What the state service stores. Postgres is the one runtime implementation; the route tests
/// run against `InMemoryBackend`, a test-only fake.
#[async_trait]
pub trait DatabaseBackend: Send + Sync {
    /// Record or update a task's stamp. Only Postgres implements this — see `NO_STAMPS`.
    async fn put_stamp(&self, _stamp: Stamp) -> DbResult<()> {
        Err(NO_STAMPS.into())
    }

    /// Every stamp of one workflow, `task_id` ordered. One workflow is one RUN, not one
    /// experiment (`fidelity/queue.rs` builds `simtile-<seed>`) — which is why S-102c had to
    /// put an `experiment` on the stamp before anything experiment-centric was reconstructible.
    async fn get_stamps(&self, _workflow_id: &str) -> DbResult<Vec<Stamp>> {
        Err(NO_STAMPS.into())
    }

    /// Every workflow id holding a stamp, sorted. What `--down` archives: one database
    /// serves every run on its fleet, not only the one a teardown happens to name.
    async fn workflows(&self) -> DbResult<Vec<String>> {
        Err(NO_STAMPS.into())
    }

    /// Record what a device says about its own liveness (S-155). `reported_ms` is the
    /// SERVICE's clock, stamped by the route — never the device's.
    async fn put_heartbeat(&self, _beat: DeviceBeat) -> DbResult<()> {
        Err(NO_BEATS.into())
    }

    /// Every device's latest heartbeat, `client_id` ordered. NO route reads it: the
    /// `GET /clients/heartbeats` that did had no caller in the fleet and was deleted (the
    /// pods' liveness is the exec probe on each device's heartbeat FILE). Kept as the
    /// read-back the backend and route tests verify `put_heartbeat` with, test-only so the
    /// service carries no read it never serves.
    #[cfg(test)]
    async fn get_heartbeats(&self) -> DbResult<Vec<DeviceBeat>> {
        Err(NO_BEATS.into())
    }

    async fn register_client(&self, client_id: String) -> DbResult<()>;
    async fn set_state(&self, client_id: &str, state: ClientState) -> DbResult<()>;
    async fn set_capabilities(
        &self,
        client_id: &str,
        capabilities: DeviceCapabilities,
    ) -> DbResult<()>;
    async fn health_check(&self) -> DbResult<()>;

    /// One device's state. NO route reads it: `GET /clients/{id}/state` had no caller in the
    /// fleet and was deleted. Kept, test-only like `get_heartbeats`, as the read-back the
    /// backend and route tests verify `register_client` and `set_state` with.
    #[cfg(test)]
    async fn get_state(&self, client_id: &str) -> DbResult<Option<ClientState>>;

    /// The devices advertising `operation`. Test-only for the same reason as `get_state`
    /// (`GET /clients/by-operation/{op}` was deleted): the read-back `set_capabilities` is
    /// verified with.
    #[cfg(test)]
    async fn get_clients_by_operation(&self, operation: Operation) -> DbResult<Vec<String>>;
}

#[cfg(test)]
mod tests {
    // `DbError` is the wire type: every handler in api.rs turns one into a 500 whose body is
    // this struct serialized, and every backend builds one from a `String` or `&str` via the
    // two `From` impls. So the contract worth pinning is that the message survives all three
    // hops - construction, `Display`, and the JSON field name `message` the callers parse.
    // The trait's four default methods refuse rather than no-op, and that is pinned below;
    // everything it declares outright is covered by `InMemoryBackend`.
    use super::*;

    #[test]
    fn both_conversions_keep_the_message_verbatim() {
        let owned: DbError = "boom".to_string().into();
        let borrowed: DbError = "boom".into();
        assert_eq!(owned.message, "boom");
        assert_eq!(borrowed.message, "boom");
        assert_eq!(owned.to_string(), "boom");
    }

    #[test]
    fn the_question_mark_operator_converts_a_string_error() {
        fn failing() -> DbResult<()> {
            Err("no connection")?;
            Ok(())
        }
        assert_eq!(failing().unwrap_err().to_string(), "no connection");
    }

    /// Both refusals name the env var that fixes them, because the message is the only thing
    /// an operator sees: a 500 body reading "not supported" would send them to the code.
    #[test]
    fn every_refusal_says_how_to_stop_refusing() {
        for refusal in [NO_STAMPS, NO_BEATS] {
            assert!(refusal.contains("BACKEND=postgres"), "unactionable: {refusal}");
            assert!(refusal.contains("does not persist"), "reads as a bug, not a config: {refusal}");
        }
    }

    #[test]
    fn an_error_has_no_source_and_serializes_under_message() {
        let error = DbError::from("disk full");
        assert!(std::error::Error::source(&error).is_none());
        let encoded = serde_json::to_string(&error).unwrap();
        assert_eq!(encoded, "{\"message\":\"disk full\"}");
        let decoded: DbError = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.message, "disk full");
    }
}
