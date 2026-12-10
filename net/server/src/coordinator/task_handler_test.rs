#[cfg(test)]
mod tests {
    use super::super::client_manager::ClientManager;
    use super::super::task_handler::*;
    use shared::state_db::{InMemoryStateDatabase, StateDatabase};
    use std::sync::Arc;

    fn make_handler(state_db: Arc<dyn StateDatabase>) -> TaskHandler {
        TaskHandler::new(Arc::new(ClientManager::new(state_db)))
    }

    /// Completion keeps the start stamp the Running transition wrote. It used to
    /// re-read the clock, which reported every task as taking zero time — the one
    /// figure a host measuring device execution reads back.
    #[tokio::test]
    async fn completed_keeps_the_running_start_stamp() {
        let state_db: Arc<dyn StateDatabase> = Arc::new(InMemoryStateDatabase::new());
        let handler = make_handler(state_db);
        handler
            .set_task_running(
                "task-1".to_string(),
                "wf-1".to_string(),
                Some("device-1".to_string()),
                Some("transfer".to_string()),
                Some(4),
            )
            .await;
        let started = handler
            .get_task_status("task-1")
            .await
            .and_then(|r| r.started_at)
            .expect("running stamps a start");
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        handler
            .set_task_completed("task-1".to_string(), "wf-1".to_string())
            .await;
        let done = handler.get_task_status("task-1").await.expect("a status");
        assert_eq!(done.started_at.as_deref(), Some(started.as_str()));
        assert_ne!(
            done.completed_at, done.started_at,
            "a task that ran for 5ms must not report zero duration"
        );
    }
}
