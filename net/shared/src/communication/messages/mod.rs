use serde::{Deserialize, Serialize};

/// Workflow-related messages for task-based execution
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum WorkflowMessage {
    TaskAssignment {
        task_id: String,
        workflow_id: String,
        task_type: String,
        priority: u8,
        /// Mirrors `crate::Message::TaskAssignment::payload` (S-116) so the two
        /// conversions below stay lossless — a field on one enum and not the other is
        /// how the duration went missing in the first place.
        payload: Option<String>,
    },
    TaskResult {
        task_id: String,
        success: bool,
        error: Option<String>,
    },
}

/// Control plane messages for client management
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum ControlMessage {
    StateUpdate {
        client_id: String,
        state: crate::models::workflow::statedb::ClientState,
    },
}

/// Top-level envelope wrapping all message types
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub enum MessageEnvelope {
    Workflow(WorkflowMessage),
    Control(ControlMessage),
}

impl WorkflowMessage {
    pub fn task_assignment(
        task_id: String,
        workflow_id: String,
        task_type: String,
        priority: u8,
        payload: Option<String>,
    ) -> Self {
        WorkflowMessage::TaskAssignment {
            task_id,
            workflow_id,
            task_type,
            priority,
            payload,
        }
    }

    pub fn task_result(task_id: String, success: bool, error: Option<String>) -> Self {
        WorkflowMessage::TaskResult {
            task_id,
            success,
            error,
        }
    }
}

impl ControlMessage {
    pub fn state_update(
        client_id: String,
        state: crate::models::workflow::statedb::ClientState,
    ) -> Self {
        ControlMessage::StateUpdate { client_id, state }
    }
}

impl MessageEnvelope {
    /// Wrap a workflow-plane `Message`; `None` for any other variant.
    fn from_workflow_message(msg: crate::Message) -> Option<Self> {
        let workflow = match msg {
            crate::Message::TaskAssignment {
                task_id,
                workflow_id,
                task_type,
                priority,
                payload,
            } => {
                WorkflowMessage::task_assignment(task_id, workflow_id, task_type, priority, payload)
            }
            crate::Message::TaskResult {
                task_id,
                success,
                error,
            } => WorkflowMessage::task_result(task_id, success, error),
            _ => return None,
        };
        Some(MessageEnvelope::Workflow(workflow))
    }

    /// Wrap a control-plane `Message`; `None` for any other variant.
    fn from_control_message(msg: crate::Message) -> Option<Self> {
        let control = match msg {
            crate::Message::StateUpdate { client_id, state } => {
                ControlMessage::state_update(client_id, state)
            }
            _ => return None,
        };
        Some(MessageEnvelope::Control(control))
    }
}

// Conversion from old Message enum to MessageEnvelope
impl From<crate::Message> for MessageEnvelope {
    fn from(msg: crate::Message) -> Self {
        Self::from_workflow_message(msg.clone())
            .or_else(|| Self::from_control_message(msg))
            .expect("All Message variants should be covered")
    }
}

impl MessageEnvelope {
    /// `crate::Message` lives in `lib.rs` and has no constructors of its own,
    /// so these two build its workflow-plane variants from loose fields.
    fn assignment_message(
        task_id: String,
        workflow_id: String,
        task_type: String,
        priority: u8,
        payload: Option<String>,
    ) -> crate::Message {
        crate::Message::TaskAssignment {
            task_id,
            workflow_id,
            task_type,
            priority,
            payload,
        }
    }

    fn result_message(task_id: String, success: bool, error: Option<String>) -> crate::Message {
        crate::Message::TaskResult {
            task_id,
            success,
            error,
        }
    }

    fn workflow_to_message(workflow: WorkflowMessage) -> crate::Message {
        match workflow {
            WorkflowMessage::TaskAssignment {
                task_id,
                workflow_id,
                task_type,
                priority,
                payload,
            } => Self::assignment_message(task_id, workflow_id, task_type, priority, payload),
            WorkflowMessage::TaskResult {
                task_id,
                success,
                error,
            } => Self::result_message(task_id, success, error),
        }
    }

    fn control_to_message(control: ControlMessage) -> crate::Message {
        match control {
            ControlMessage::StateUpdate { client_id, state } => {
                crate::Message::StateUpdate { client_id, state }
            }
        }
    }
}

// Conversion from MessageEnvelope back to old Message enum
impl From<MessageEnvelope> for crate::Message {
    fn from(envelope: MessageEnvelope) -> Self {
        match envelope {
            MessageEnvelope::Workflow(workflow) => MessageEnvelope::workflow_to_message(workflow),
            MessageEnvelope::Control(control) => MessageEnvelope::control_to_message(control),
        }
    }
}
