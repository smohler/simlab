#[cfg(test)]
mod tests {
    use super::super::DatabaseClient;
    use crate::state_db::{ClientState, StateDatabase};

    /// Bind port 0 to reserve a free ephemeral port, then drop it so nothing listens.
    fn unused_local_url() -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind 0");
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        format!("http://127.0.0.1:{}", port)
    }

    async fn expect_transport_error(state: ClientState) {
        let client = DatabaseClient::new(unused_local_url());
        let err = client
            .set_state("dev-1", state)
            .await
            .expect_err("nothing is listening on that port");
        let msg = err.to_string();
        assert!(msg.starts_with("Request failed:"), "got: {}", msg);
    }

    #[test]
    fn test_client_creation() {
        let client = DatabaseClient::new("http://localhost:9090".to_string());
        assert_eq!(client.url("/test"), "http://localhost:9090/test");
    }

    #[test]
    fn test_url_construction() {
        let client = DatabaseClient::new("http://db:9090".to_string());
        assert_eq!(client.url("/clients"), "http://db:9090/clients");
        assert_eq!(
            client.url("/clients/test/state"),
            "http://db:9090/clients/test/state"
        );
    }

    #[tokio::test]
    async fn test_set_state_available_without_service() {
        expect_transport_error(ClientState::AVAILABLE).await;
    }

    #[tokio::test]
    async fn test_set_state_processing_without_service() {
        expect_transport_error(ClientState::PROCESSING).await;
    }
}
