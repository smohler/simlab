//! Cross-cutting support modules: shared configuration constants and utilities.
//!
//! Grouped here to keep `shared/src/` within the subfolder limit. Both children
//! are re-exported from `lib.rs`, so `shared::config::*` and `shared::utils::*`
//! keep their original paths.

pub mod config;
pub mod utils;
