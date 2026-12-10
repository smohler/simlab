// Re-export Message enum from lib.rs
// The Message enum is currently defined in lib.rs
// This module provides a logical location for message-related types
pub use crate::Message;

#[cfg(test)]
mod tests {
    // This module is only a re-export, so there is exactly one thing to test: that the
    // path still resolves to crate::Message and not to a divergent copy. take_root() only
    // accepts the type named in lib.rs, so passing it a value built through this module's
    // path is what proves the two are the same type; the round trip guards the wire form.
    use super::*;

    fn take_root(message: crate::Message) -> String {
        serde_json::to_string(&message).unwrap()
    }

    fn every_variant() -> Vec<Message> {
        vec![
            Message::StateUpdate {
                client_id: "c1".to_string(),
                state: crate::state_db::ClientState::RECEIVING,
            },
            Message::TaskResult {
                task_id: "t1".to_string(),
                success: false,
                error: Some("boom".to_string()),
            },
        ]
    }

    #[test]
    fn the_re_export_is_the_type_declared_in_lib() {
        let through_module = Message::StateUpdate {
            client_id: "c1".to_string(),
            state: crate::state_db::ClientState::AVAILABLE,
        };
        let encoded = take_root(through_module);
        assert!(encoded.contains("StateUpdate"));
        assert!(encoded.contains("c1"));
    }

    #[test]
    fn every_variant_survives_a_json_round_trip() {
        for original in every_variant() {
            let encoded = serde_json::to_string(&original).unwrap();
            let decoded: Message = serde_json::from_str(&encoded).unwrap();
            assert_eq!(decoded, original);
        }
    }
}
