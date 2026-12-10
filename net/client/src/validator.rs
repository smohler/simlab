use crate::logging::{CAPABILITIES_LOADED, SERVICE, VALIDATION_FAILED};
use std::collections::HashSet;

/// Device capabilities for validation
pub(crate) struct DeviceValidator {
    client_id: String,
    supported_operations: HashSet<String>,
}

impl DeviceValidator {
    /// `None` or empty accepts every operation — SINGLE mode's unset `DEVICE_OPERATIONS`,
    /// kept for backward compatibility. The list comes from `pool::Device`, not the env.
    pub(crate) fn new(client_id: String, operations: Option<&[String]>) -> Self {
        let supported_operations: HashSet<String> = operations
            .unwrap_or_default()
            .iter()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        log_capabilities(&client_id, &supported_operations);

        Self {
            client_id,
            supported_operations,
        }
    }

    pub(crate) fn can_execute(&self, task_type: &str) -> bool {
        // If no operations configured, accept everything (backward compatibility)
        if self.supported_operations.is_empty() {
            return true;
        }

        self.supported_operations
            .contains(&task_type.to_lowercase())
    }

    pub(crate) fn get_error_message(&self, task_type: &str) -> String {
        let supported_list: Vec<String> = self
            .supported_operations
            .iter()
            .map(|s| s.to_string())
            .collect();
        format!(
            "{} cannot perform '{}' operation (only supports: {})",
            self.client_id,
            task_type,
            supported_list.join(", ")
        )
    }
}

fn log_capabilities(client_id: &str, supported_operations: &HashSet<String>) {
    if supported_operations.is_empty() {
        log_no_operations(client_id);
    } else {
        log_operations_loaded(client_id, supported_operations);
    }
}

fn log_no_operations(client_id: &str) {
    tracing::warn!(
        service = SERVICE,
        client_id = %client_id,
        "{} [{}] No operations configured - will accept all tasks",
        VALIDATION_FAILED, SERVICE
    );
}

fn log_operations_loaded(client_id: &str, supported_operations: &HashSet<String>) {
    tracing::info!(
        service = SERVICE,
        client_id = %client_id,
        operations = ?supported_operations,
        "{} [{}] Device capabilities loaded: {:?}",
        CAPABILITIES_LOADED, SERVICE, supported_operations
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a validator from a literal set, bypassing `new`'s normalisation.
    fn validator(client_id: &str, operations: &[&str]) -> DeviceValidator {
        DeviceValidator {
            client_id: client_id.to_string(),
            supported_operations: operations.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn empty_capabilities_accept_every_operation() {
        let validator = validator("dev-1", &[]);
        assert!(validator.can_execute("transfer"));
        assert!(validator.can_execute("anything-at-all"));
    }

    #[test]
    fn configured_capabilities_gate_on_the_operation() {
        let validator = validator("dev-1", &["transfer", "seal"]);
        assert!(validator.can_execute("transfer"));
        assert!(validator.can_execute("seal"));
        assert!(!validator.can_execute("centrifuge"));
    }

    #[test]
    fn can_execute_is_case_insensitive() {
        let validator = validator("dev-1", &["transfer"]);
        assert!(validator.can_execute("TRANSFER"));
        assert!(validator.can_execute("Transfer"));
    }

    #[test]
    fn error_message_names_the_device_and_the_operation() {
        let validator = validator("dev-1", &["seal"]);
        assert_eq!(
            validator.get_error_message("centrifuge"),
            "dev-1 cannot perform 'centrifuge' operation (only supports: seal)"
        );
    }
}
