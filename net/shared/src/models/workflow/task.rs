use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub task_id: String,
    pub workflow_id: String,
    pub task_type: String,
    pub status: TaskStatus,
    pub assigned_client: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum TaskStatus {
    Pending,
    Assigned,
    Running,
    Completed,
    Failed,
}

#[cfg(test)]
mod tests {
    // Task is the wire form of an assignment, and assigned_client is the field that makes
    // it meaningful: an Option that must stay None through a round trip when nothing is
    // assigned rather than decoding as an empty string. The status set here is a plain
    // enum with no payload, so it encodes as a bare variant name — pinned below.
    use super::*;
    use proptest::prelude::*;

    fn task(assigned_client: Option<String>) -> Task {
        Task {
            task_id: "t1".to_string(),
            workflow_id: "wf-1".to_string(),
            task_type: "transfer".to_string(),
            status: TaskStatus::Pending,
            assigned_client,
        }
    }

    #[test]
    fn an_unassigned_task_keeps_a_null_client() {
        let encoded = serde_json::to_string(&task(None)).unwrap();
        assert!(encoded.contains("\"assigned_client\":null"));
        let decoded: Task = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.assigned_client, None);
    }

    #[test]
    fn status_encodes_as_a_bare_variant_name() {
        let encoded = serde_json::to_string(&TaskStatus::Assigned).unwrap();
        assert_eq!(encoded, "\"Assigned\"");
        let decoded: TaskStatus = serde_json::from_str("\"Failed\"").unwrap();
        assert_eq!(decoded, TaskStatus::Failed);
    }

    #[test]
    fn a_task_missing_its_status_is_rejected() {
        let body = r#"{"task_id":"t1","workflow_id":"wf-1","task_type":"transfer"}"#;
        assert!(serde_json::from_str::<Task>(body).is_err());
    }

    proptest! {
        #[test]
        fn the_assigned_client_survives_a_json_round_trip(client in "[a-z0-9-]{1,10}") {
            let original = task(Some(client.clone()));
            let encoded = serde_json::to_string(&original).unwrap();
            let decoded: Task = serde_json::from_str(&encoded).unwrap();
            prop_assert_eq!(decoded.assigned_client, Some(client));
            prop_assert_eq!(decoded.task_type, original.task_type);
        }
    }
}
