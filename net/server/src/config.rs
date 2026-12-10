//! Server service configuration
//!
//! Compile-time defaults with runtime overrides via environment variables. `NATS_URL` and
//! `ORCHESTRATOR_URL` were read here for the NATS transports and the orchestrator callback,
//! both deleted; the fleet manifest never set either.

use shared::config::*;

/// Server service configuration
pub struct ServerConfig {
    /// Where the API listens: `HTTPS_ADDR`, else `BIND_ADDRESS:PORT`.
    pub https_addr: String,
    pub database_url: Option<String>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            https_addr: format!("{}:{}", DEFAULT_BIND_ADDRESS, DEFAULT_HTTP_PORT),
            database_url: None,
        }
    }
}

impl ServerConfig {
    /// Create config from environment variables with fallback to defaults
    pub fn from_env() -> Self {
        Self {
            https_addr: Self::env_addr(),
            database_url: std::env::var("DATABASE_URL").ok(),
        }
    }

    /// The listen address from `HTTPS_ADDR`, or `BIND_ADDRESS` and `PORT`.
    fn env_addr() -> String {
        let port = std::env::var("PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(DEFAULT_HTTP_PORT);
        let bind_address =
            std::env::var("BIND_ADDRESS").unwrap_or_else(|_| DEFAULT_BIND_ADDRESS.to_string());
        std::env::var("HTTPS_ADDR").unwrap_or_else(|_| format!("{}:{}", bind_address, port))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = ServerConfig::default();
        assert_eq!(config.https_addr, "0.0.0.0:8080");
        assert_eq!(config.database_url, None);
    }
}
