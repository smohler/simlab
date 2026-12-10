use crate::logging::{SERVICE, STATE_AVAILABLE, STATE_ERROR, STATE_PROCESSING};
use shared::state_db::ClientState;
use shared::{ClientCommunication, Message};

pub struct StateReporter;

impl StateReporter {
    pub fn new() -> Self {
        Self
    }

    pub async fn report_state(
        &self,
        transport: &impl ClientCommunication,
        client_id: &str,
        state: ClientState,
    ) -> Result<(), Box<dyn std::error::Error>> {
        log_reporting(client_id, state);
        let state_update = Message::StateUpdate {
            client_id: client_id.to_string(),
            state,
        };
        match transport.send(state_update).await {
            Ok(_) => Ok(()),
            Err(e) => {
                log_failure(client_id, state, &e);
                Err(e)
            }
        }
    }
}

fn log_reporting(client_id: &str, state: ClientState) {
    let icon = match state {
        ClientState::AVAILABLE => STATE_AVAILABLE,
        // No icon of its own: RECEIVING is the leading edge of processing (S-156), and a
        // third glyph in the log would suggest a third kind of event rather than a boundary.
        ClientState::RECEIVING | ClientState::PROCESSING => STATE_PROCESSING,
    };
    tracing::debug!(
        service = SERVICE,
        client_id = %client_id,
        state = ?state,
        "{} [{}] Reporting state: {:?}",
        icon, SERVICE, state
    );
}

fn log_failure(client_id: &str, state: ClientState, e: &dyn std::fmt::Display) {
    tracing::error!(
        service = SERVICE,
        client_id = %client_id,
        state = ?state,
        error = %e,
        "{} [{}] Failed to report state {:?}: {}",
        STATE_ERROR, SERVICE, state, e
    );
}

impl Default for StateReporter {
    fn default() -> Self {
        Self::new()
    }
}
