#[cfg(test)]
mod tests {
    use super::super::*;

    #[tokio::test]
    async fn test_no_check_before_scheduled_time() {
        let mut disconnect_sim = DisconnectSimulation::new();

        // Don't wait - should not check yet
        let result = disconnect_sim
            .check_and_maybe_disconnect("test-client", 1.0)
            .await;

        // Should not disconnect because check time hasn't arrived yet
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_default_trait() {
        let mut disconnect_sim = DisconnectSimulation::default();

        // Same behaviour as new(): first check is 10-30s out, so this is a no-op
        let result = disconnect_sim
            .check_and_maybe_disconnect("test-client", 1.0)
            .await;

        assert!(result.is_ok());
    }
}
