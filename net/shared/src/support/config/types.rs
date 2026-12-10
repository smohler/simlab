//! Configuration helper functions and type utilities
//!
//! This module provides zero-cost abstractions for common configuration patterns
//! like URL construction, socket address parsing, and duration conversions.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

/// Parse a host and port into a SocketAddr
///
/// If the host is a valid IP address, use it directly.
/// Otherwise, default to 0.0.0.0 (bind to all interfaces).
pub fn parse_socket_addr(host: &str, port: u16) -> SocketAddr {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return SocketAddr::new(ip, port);
    }

    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)), port)
}

/// Convert seconds to Duration
#[inline]
pub fn parse_duration_secs(secs: u64) -> Duration {
    Duration::from_secs(secs)
}

/// Convert milliseconds to Duration
#[inline]
pub fn parse_duration_millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// Build HTTP URL from host and port
pub fn build_url(host: &str, port: u16) -> String {
    format!("http://{}:{}", host, port)
}

/// Build HTTPS URL from host and port
pub fn build_secure_url(host: &str, port: u16) -> String {
    format!("https://{}:{}", host, port)
}

/// Normalize URL by ensuring it has http:// or https:// prefix
///
/// If addr already has a protocol prefix, return as-is.
/// Otherwise, prepend http:// for backward compatibility.
pub fn normalize_http_url(addr: &str) -> String {
    if addr.starts_with("http://") || addr.starts_with("https://") {
        addr.to_string()
    } else {
        format!("http://{}", addr)
    }
}

/// Parse bind address string into "host:port" format
///
/// If bind_addr already contains a colon, return as-is.
/// Otherwise, prepend 0.0.0.0 with the default port.
pub fn parse_bind_address(bind_addr: &str, default_port: u16) -> String {
    if bind_addr.contains(':') {
        bind_addr.to_string()
    } else {
        format!("0.0.0.0:{}", default_port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_socket_addr_with_ip() {
        let addr = parse_socket_addr("127.0.0.1", 8080);
        assert_eq!(addr.port(), 8080);
        assert_eq!(addr.ip().to_string(), "127.0.0.1");
    }

    #[test]
    fn test_parse_socket_addr_with_hostname() {
        let addr = parse_socket_addr("localhost", 8080);
        assert_eq!(addr.port(), 8080);
        assert_eq!(addr.ip().to_string(), "0.0.0.0");
    }

    #[test]
    fn test_parse_duration_secs() {
        let duration = parse_duration_secs(300);
        assert_eq!(duration.as_secs(), 300);
    }

    #[test]
    fn test_parse_duration_millis() {
        let duration = parse_duration_millis(1000);
        assert_eq!(duration.as_millis(), 1000);
    }

    #[test]
    fn test_build_url() {
        assert_eq!(build_url("localhost", 8080), "http://localhost:8080");
        assert_eq!(build_url("server", 9090), "http://server:9090");
    }

    #[test]
    fn test_build_secure_url() {
        assert_eq!(
            build_secure_url("localhost", 8080),
            "https://localhost:8080"
        );
    }

    #[test]
    fn test_normalize_http_url_with_prefix() {
        assert_eq!(
            normalize_http_url("http://localhost:8080"),
            "http://localhost:8080"
        );
        assert_eq!(
            normalize_http_url("https://server:443"),
            "https://server:443"
        );
    }

    #[test]
    fn test_normalize_http_url_without_prefix() {
        assert_eq!(
            normalize_http_url("localhost:8080"),
            "http://localhost:8080"
        );
        assert_eq!(normalize_http_url("server:9090"), "http://server:9090");
    }

    #[test]
    fn test_parse_bind_address_with_port() {
        assert_eq!(parse_bind_address("127.0.0.1:8080", 9090), "127.0.0.1:8080");
        assert_eq!(parse_bind_address("0.0.0.0:8080", 9090), "0.0.0.0:8080");
    }

    #[test]
    fn test_parse_bind_address_without_port() {
        assert_eq!(parse_bind_address("127.0.0.1", 8080), "0.0.0.0:8080");
        assert_eq!(parse_bind_address("localhost", 9090), "0.0.0.0:9090");
    }
}
