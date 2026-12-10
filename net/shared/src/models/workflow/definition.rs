use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workflow {
    pub workflow_id: String,
    pub name: String,
    pub tasks: Vec<String>,
    pub status: WorkflowStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum WorkflowStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[cfg(test)]
mod tests {
    // Workflow is a wire type: it crosses the orchestrator/server boundary as JSON, so
    // what matters is that every field survives a round trip and that the five statuses
    // stay distinguishable after encoding. WorkflowStatus carries no payload here, so it
    // encodes as a bare string — pinned below so a later rename is caught, not shipped.
    use super::*;
    use proptest::prelude::*;

    fn all_statuses() -> Vec<WorkflowStatus> {
        vec![
            WorkflowStatus::Pending,
            WorkflowStatus::Running,
            WorkflowStatus::Completed,
            WorkflowStatus::Failed,
            WorkflowStatus::Cancelled,
        ]
    }

    #[test]
    fn status_encodes_as_a_bare_variant_name() {
        let encoded = serde_json::to_string(&WorkflowStatus::Running).unwrap();
        assert_eq!(encoded, "\"Running\"");
        let decoded: WorkflowStatus = serde_json::from_str("\"Cancelled\"").unwrap();
        assert_eq!(decoded, WorkflowStatus::Cancelled);
    }

    #[test]
    fn an_unknown_status_is_rejected() {
        let decoded = serde_json::from_str::<WorkflowStatus>("\"Paused\"");
        assert!(decoded.is_err());
    }

    #[test]
    fn the_five_statuses_stay_distinct_after_encoding() {
        let mut encoded: Vec<String> = all_statuses()
            .iter()
            .map(|s| serde_json::to_string(s).unwrap())
            .collect();
        encoded.sort();
        let total = encoded.len();
        encoded.dedup();
        assert_eq!(encoded.len(), total);
    }

    proptest! {
        #[test]
        fn workflow_survives_a_json_round_trip(name in "[a-z ]{1,12}", tasks in 0usize..5) {
            let original = Workflow {
                workflow_id: "wf-1".to_string(),
                name: name.clone(),
                tasks: (0..tasks).map(|n| format!("t{n}")).collect(),
                status: WorkflowStatus::Running,
            };
            let encoded = serde_json::to_string(&original).unwrap();
            let decoded: Workflow = serde_json::from_str(&encoded).unwrap();
            prop_assert_eq!(decoded.name, name);
            prop_assert_eq!(decoded.tasks.len(), tasks);
            prop_assert_eq!(decoded.status, original.status);
        }
    }
}
