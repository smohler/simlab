#[cfg(test)]
mod tests {
    use super::super::InMemoryBackend;
    use crate::traits::{DatabaseBackend, Stamp};
    use shared::state_db::ClientState;

    async fn registered(ids: &[&str]) -> InMemoryBackend {
        let backend = InMemoryBackend::new();
        for id in ids {
            backend.register_client((*id).to_string()).await.unwrap();
        }
        backend
    }

    #[tokio::test]
    async fn test_register_client() {
        let backend = InMemoryBackend::new();
        let result = backend.register_client("client1".to_string()).await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_set_and_get_state() {
        let backend = registered(&["client1"]).await;
        backend
            .set_state("client1", ClientState::PROCESSING)
            .await
            .unwrap();

        let state = backend.get_state("client1").await.unwrap();
        assert_eq!(state, Some(ClientState::PROCESSING));
    }

    #[tokio::test]
    async fn test_states_are_kept_per_client() {
        let backend = registered(&["client1", "client2"]).await;
        backend
            .set_state("client2", ClientState::PROCESSING)
            .await
            .unwrap();

        let first = backend.get_state("client1").await.unwrap();
        let second = backend.get_state("client2").await.unwrap();
        assert_eq!(first, Some(ClientState::AVAILABLE));
        assert_eq!(second, Some(ClientState::PROCESSING));
    }

    /// S-102a: the trait's default REFUSES a stamp by name, and this fake keeps that default.
    /// An `Ok(())` would be the S-100 defect — the writer cannot tell a dropped stamp from a
    /// stored one, and the error is the only thing that says which `BACKEND` can hold it.
    #[tokio::test]
    async fn stamps_are_refused_by_name_never_silently_dropped() {
        let backend = InMemoryBackend::new();
        let stamp = Stamp {
            task_id: "t1".to_string(),
            workflow_id: "wf1".to_string(),
            device: None,
            op: None,
            experiment: None,
            attempt: None,
            policy: None,
            submitted: None,
            started: None,
            ended: None,
            status: "pending".to_string(),
        };
        let refusal = backend.put_stamp(stamp).await.unwrap_err().to_string();
        assert!(refusal.contains("BACKEND=postgres"), "{refusal}");
        assert!(backend.get_stamps("wf1").await.is_err(), "an empty Vec reads as no tasks");
    }

    /// S-155 goes the OTHER way from the stamp above: the fake stores heartbeats, so the
    /// heartbeat routes are testable without a database container.
    #[tokio::test]
    async fn heartbeats_are_stored_here_rather_than_refused() {
        let backend = InMemoryBackend::new();
        let beat = shared::liveness::Heartbeat { reported_ms: 42, poll: None };
        let written = shared::liveness::DeviceBeat { client_id: "d1".to_string(), beat };
        backend.put_heartbeat(written.clone()).await.unwrap();
        assert_eq!(backend.get_heartbeats().await.unwrap(), vec![written]);
    }
}
