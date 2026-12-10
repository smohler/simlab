//! The client and capability tables' DDL, the state column mapping and the by-operation
//! filter, kept apart from `postgres.rs` (which holds the statements and the pool) so the
//! mapping is testable without a server. They were shared with a sqlite backend, deleted.

use crate::logging::{SERVICE, STATE_PERSISTED};
#[cfg(test)]
use shared::models::operation::Operation;
use shared::state_db::ClientState;

/// `IF NOT EXISTS`, so re-running `init_schema` against an existing database is safe.
pub const CREATE_CLIENTS_TABLE: &str = r#"
            CREATE TABLE IF NOT EXISTS clients (
                id TEXT PRIMARY KEY,
                state TEXT NOT NULL
            )
            "#;

pub const CREATE_CAPABILITIES_TABLE: &str = r#"
            CREATE TABLE IF NOT EXISTS capabilities (
                client_id TEXT PRIMARY KEY,
                device_type TEXT NOT NULL,
                operations TEXT NOT NULL,
                FOREIGN KEY (client_id) REFERENCES clients (id)
            )
            "#;

/// Map a `ClientState` to its stored column value. The mapping itself moved onto the enum
/// (S-156) so a fourth state cannot be written by one side and unreadable by the other.
pub fn state_str(state: ClientState) -> &'static str {
    state.as_str()
}

/// Map a stored column value back to a `ClientState`.
///
/// Fail-OPEN, and pinned as such by `an_unrecognised_column_value_reads_as_available`. That
/// is a hazard, not a nicety: an unreadable value reports a device ready for work, so a bad
/// write hands an instrument a task instead of hiding it. Left as-is by S-156 because
/// flipping it needs a state to fail INTO, and inventing one to hold a decode error would
/// put a parser's problem in the lab's vocabulary. Test-only since `GET /clients/{id}/state`
/// was deleted: only the `get_state` read-back decodes the column.
#[cfg(test)]
pub fn parse_state(state_str: &str) -> ClientState {
    ClientState::parse(state_str).unwrap_or(ClientState::AVAILABLE)
}

pub fn log_state_persisted(backend: &'static str, client_id: &str, state: ClientState) {
    tracing::debug!(
        service = SERVICE,
        client_id = %client_id,
        state = ?state,
        backend,
        "{} [{}] State persisted to {}: {:?}",
        STATE_PERSISTED, SERVICE, backend, state
    );
}

/// Which of a capabilities dump advertise `operation`. The table is read whole and filtered
/// here because `operations` is a JSON string column, not a relation. Test-only, like the
/// `get_clients_by_operation` read-back that calls it.
#[cfg(test)]
pub fn matching_clients(rows: Vec<(String, String, String)>, operation: Operation) -> Vec<String> {
    let mut matching = Vec::new();
    for (client_id, _device_type, operations_json) in rows {
        let operations: Result<Vec<Operation>, _> = serde_json::from_str(&operations_json);
        if let Ok(ops) = operations
            && ops.contains(&operation)
        {
            matching.push(client_id);
        }
    }
    matching
}

#[cfg(test)]
#[path = "rows_test.rs"]
mod rows_test;
