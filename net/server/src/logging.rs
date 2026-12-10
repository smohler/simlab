pub const SERVICE: &str = "SERVER";

// Task queue operations
pub const TASK_QUEUED: &str = "📦";
pub const TASK_ASSIGNED: &str = "➡️";

// Device reports
pub const CALLBACK_RECEIVED: &str = "📞";

// The other ten prefixes (received, polled, registered, polling, available, busy, routed,
// retry, depth, empty) marked paths that were deleted or never logged, and went with them.

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Every log prefix in this module, so the checks below cover all of them.
    const ALL_PREFIXES: [&str; 3] = [TASK_QUEUED, TASK_ASSIGNED, CALLBACK_RECEIVED];

    /// `main.rs` passes the literal "SERVER" to `init_logging`; log filtering
    /// and `just analyze-logs` rely on both spellings agreeing.
    #[test]
    fn test_service_tag_matches_logging_init_literal() {
        assert_eq!(SERVICE, "SERVER");
    }

    /// Duplicate prefixes would make two event classes indistinguishable to
    /// the grep-based log analysis.
    #[test]
    fn test_log_prefixes_are_distinct() {
        let unique: HashSet<&&str> = ALL_PREFIXES.iter().collect();
        assert_eq!(unique.len(), ALL_PREFIXES.len());
    }

    #[test]
    fn test_log_prefixes_are_non_empty() {
        assert!(ALL_PREFIXES.iter().all(|prefix| !prefix.is_empty()));
    }
}
