use std::net::SocketAddr;

#[derive(Debug, Clone)]
pub struct DatabaseConfig {
    pub socket_addr: SocketAddr,
    pub backend_type: String,
    pub postgres: PostgresConfig,
}

/// `POSTGRES_URL`, not `DATABASE_URL`: the fleet already uses `DATABASE_URL` for the other
/// services' pointer at THIS service (`http://database:9090`), so reading it here would
/// hand the pool an HTTP address.
#[derive(Debug, Clone)]
pub struct PostgresConfig {
    pub url: String,
    pub max_connections: u32,
}

// Defaults live in `Default` alone rather than a `default_*` fn per field, as elsewhere in
// this file.
impl Default for PostgresConfig {
    fn default() -> Self {
        Self {
            url: "postgres://simlab:simlab@postgres:5432/simlab".to_string(),
            max_connections: 10,
        }
    }
}

impl PostgresConfig {
    fn from_env() -> Self {
        let fallback = Self::default();
        let parsed = std::env::var("POSTGRES_MAX_CONNECTIONS")
            .ok()
            .and_then(|s| s.parse().ok());
        Self {
            url: std::env::var("POSTGRES_URL").unwrap_or(fallback.url),
            max_connections: parsed.unwrap_or(fallback.max_connections),
        }
    }
}

/// `Postgres`, ` postgres ` and `POSTGRES` name one backend; `in-memory` normalizes to
/// `in_memory`, so a deleted backend is refused under the name it was asked for.
pub fn normalize_name(name: &str) -> String {
    name.trim().to_lowercase().replace('-', "_")
}

impl DatabaseConfig {
    const fn default_port() -> u16 {
        9090
    }

    fn default_bind_address() -> String {
        "0.0.0.0".to_string()
    }

    fn default_backend_type() -> String {
        "postgres".to_string()
    }

    fn env_port() -> u16 {
        let parsed = std::env::var("PORT").ok().and_then(|s| s.parse().ok());
        parsed.unwrap_or(Self::default_port())
    }

    fn env_bind_address() -> String {
        std::env::var("BIND_ADDRESS").unwrap_or_else(|_| Self::default_bind_address())
    }

    /// The fleet manifest writes `BACKEND`; MPN's old `server-client` compose file (since
    /// deleted) wrote `DB_BACKEND`. Reading just the latter once meant the fleet ran the
    /// default while its own file asked for another backend, in silence. Both names are read
    /// and normalized; `determine_backend` refuses any that is not postgres.
    fn env_backend_type() -> String {
        let named = std::env::var("DB_BACKEND").or_else(|_| std::env::var("BACKEND"));
        named.map_or_else(|_| Self::default_backend_type(), |s| normalize_name(&s))
    }

    fn socket_addr(bind_address: &str, port: u16) -> SocketAddr {
        let addr_str = format!("{}:{}", bind_address, port);
        addr_str.parse().expect("Invalid bind address/port")
    }

    pub fn from_env() -> Self {
        let bind_address = Self::env_bind_address();
        let port = Self::env_port();
        Self {
            socket_addr: Self::socket_addr(&bind_address, port),
            backend_type: Self::env_backend_type(),
                        postgres: PostgresConfig::from_env(),
        }
    }
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            socket_addr: format!("{}:{}", Self::default_bind_address(), Self::default_port())
                .parse()
                .unwrap(),
            backend_type: Self::default_backend_type(),
                        postgres: PostgresConfig::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = DatabaseConfig::default();
        assert_eq!(config.socket_addr.to_string(), "0.0.0.0:9090");
        assert_eq!(config.backend_type, "postgres");
    }
}
