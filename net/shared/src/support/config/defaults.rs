//! Shared default configuration values
//!
//! This module provides compile-time constants used across all microservices
//! in the lab workflow orchestration system.

/// Default HTTP port for web services (Orchestrator, Server, Compiler, User)
pub const DEFAULT_HTTP_PORT: u16 = 8080;

/// Default database service port
pub const DEFAULT_DATABASE_PORT: u16 = 9090;

/// Default bind address for all services
pub const DEFAULT_BIND_ADDRESS: &str = "0.0.0.0";

/// Default localhost hostname
pub const DEFAULT_LOCALHOST: &str = "localhost";

/// Default task execution timeout in seconds
pub const DEFAULT_TASK_TIMEOUT_SECS: u64 = 300;

/// Default workflow execution timeout in seconds
pub const DEFAULT_WORKFLOW_TIMEOUT_SECS: u64 = 30;

/// Default HTTP client timeout in seconds
pub const DEFAULT_HTTP_TIMEOUT_SECS: u64 = 30;

/// Default message retention time in JetStream (seconds)
pub const DEFAULT_MESSAGE_RETENTION_SECS: u64 = 300;

/// Default polling interval for client task requests (milliseconds)
pub const DEFAULT_POLL_INTERVAL_MS: u64 = 1000;

/// HTTP protocol prefix
pub const HTTP_PREFIX: &str = "http://";

/// HTTPS protocol prefix
pub const HTTPS_PREFIX: &str = "https://";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_port_constants() {
        assert_eq!(DEFAULT_HTTP_PORT, 8080);
        assert_eq!(DEFAULT_DATABASE_PORT, 9090);
    }

    #[test]
    fn test_network_constants() {
        assert_eq!(DEFAULT_BIND_ADDRESS, "0.0.0.0");
        assert_eq!(DEFAULT_LOCALHOST, "localhost");
    }

    #[test]
    fn test_timeout_constants() {
        assert_eq!(DEFAULT_TASK_TIMEOUT_SECS, 300);
        assert_eq!(DEFAULT_WORKFLOW_TIMEOUT_SECS, 30);
        assert_eq!(DEFAULT_HTTP_TIMEOUT_SECS, 30);
        assert_eq!(DEFAULT_MESSAGE_RETENTION_SECS, 300);
    }

    #[test]
    fn test_protocol_prefixes() {
        assert_eq!(HTTP_PREFIX, "http://");
        assert_eq!(HTTPS_PREFIX, "https://");
    }
}
