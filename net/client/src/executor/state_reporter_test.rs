#[cfg(test)]
mod tests {
    use super::super::*;
    use async_trait::async_trait;
    use shared::state_db::ClientState;
    use shared::{ClientCommunication, CommunicationResult, Message};
    use std::sync::{Arc, Mutex};

    #[derive(Clone)]
    struct MockTransport {
        sent_messages: Arc<Mutex<Vec<Message>>>,
    }

    impl MockTransport {
        fn new() -> Self {
            Self {
                sent_messages: Arc::new(Mutex::new(Vec::new())),
            }
        }

        fn get_sent_messages(&self) -> Vec<Message> {
            self.sent_messages.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl ClientCommunication for MockTransport {
        async fn connect(&self, _addr: &str, _client_id: String) -> CommunicationResult<()> {
            Ok(())
        }

        async fn receive(&self) -> CommunicationResult<Message> {
            Ok(Message::TaskAssignment {
                task_id: "task-1".to_string(),
                workflow_id: "workflow-1".to_string(),
                task_type: "test".to_string(),
                priority: 5,
                payload: None,
            })
        }

        async fn send(&self, message: Message) -> CommunicationResult<()> {
            self.sent_messages.lock().unwrap().push(message);
            Ok(())
        }

        fn is_connected(&self) -> bool {
            true
        }
    }

    #[tokio::test]
    async fn test_report_available_state() {
        let reporter = StateReporter::new();
        let transport = MockTransport::new();

        let result = reporter
            .report_state(&transport, "client-1", ClientState::AVAILABLE)
            .await;

        assert!(result.is_ok());

        let messages = transport.get_sent_messages();
        assert_eq!(messages.len(), 1);

        match &messages[0] {
            Message::StateUpdate { client_id, state } => {
                assert_eq!(client_id, "client-1");
                assert_eq!(*state, ClientState::AVAILABLE);
            }
            _ => panic!("Expected StateUpdate message"),
        }
    }

    #[tokio::test]
    async fn test_report_processing_state() {
        let reporter = StateReporter::new();
        let transport = MockTransport::new();

        let result = reporter
            .report_state(&transport, "client-2", ClientState::PROCESSING)
            .await;

        assert!(result.is_ok());

        let messages = transport.get_sent_messages();
        match &messages[0] {
            Message::StateUpdate { client_id, state } => {
                assert_eq!(client_id, "client-2");
                assert_eq!(*state, ClientState::PROCESSING);
            }
            _ => panic!("Expected StateUpdate message"),
        }
    }

    #[tokio::test]
    async fn test_default_trait() {
        let reporter: StateReporter = Default::default();
        let transport = MockTransport::new();

        let result = reporter
            .report_state(&transport, "client-3", ClientState::AVAILABLE)
            .await;

        assert!(result.is_ok());
        assert_eq!(transport.get_sent_messages().len(), 1);
    }
}
