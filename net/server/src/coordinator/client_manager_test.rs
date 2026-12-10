#[cfg(test)]
mod tests {
    use super::super::client_manager::*;
    use shared::models::workflow::statedb::ClientState;
    use shared::state_db::{InMemoryStateDatabase, StateDatabase};
    use std::sync::Arc;

    /// CHANGED DELIBERATELY by S-156, not re-recorded: this asserted `PROCESSING`, which
    /// claimed the device had started work the server had only just sent it. Assignment is
    /// the hand-off; the device reports `PROCESSING` itself when it begins. Collapsing the
    /// two is what made "receiving instructions" unaskable.
    #[tokio::test]
    async fn assigning_hands_off_rather_than_starting() {
        let state_db = Arc::new(InMemoryStateDatabase::new());
        let manager = ClientManager::new(state_db.clone());

        state_db
            .set_state("client-1", ClientState::AVAILABLE)
            .await
            .unwrap();

        manager.assign_task("client-1", "task-1").await.unwrap();

        let state = state_db.state_of("client-1").await;
        assert_eq!(state, Some(ClientState::RECEIVING));
    }
}
