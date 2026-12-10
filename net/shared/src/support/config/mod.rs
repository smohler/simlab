//! Shared configuration module for lab workflow orchestration system
//!
//! This module provides compile-time constants and helper functions used
//! across all microservices for consistent configuration management.
//!
//! # Usage
//!
//! ```rust
//! use shared::config::*;
//!
//! // Use shared defaults
//! let port = DEFAULT_HTTP_PORT;  // 8080
//! let bind = DEFAULT_BIND_ADDRESS;  // "0.0.0.0"
//!
//! // Build URLs with helpers
//! let db_url = build_url(DEFAULT_LOCALHOST, DEFAULT_DATABASE_PORT);
//! // "http://localhost:9090"
//!
//! // Parse durations
//! let timeout = parse_duration_secs(DEFAULT_TASK_TIMEOUT_SECS);
//! ```

pub mod defaults;
pub mod types;

// Re-export all public items for convenience
pub use defaults::*;
pub use types::*;
