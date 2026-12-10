use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone)]
pub(crate) struct ClientMetrics {
    pub(crate) messages_received: Arc<AtomicU64>,
    pub(crate) messages_sent: Arc<AtomicU64>,
    pub(crate) disconnects: Arc<AtomicU64>,
    pub(crate) messages_lost_to_disconnect: Arc<AtomicU64>,
}

impl ClientMetrics {
    pub(crate) fn new() -> Self {
        Self {
            messages_received: Arc::new(AtomicU64::new(0)),
            messages_sent: Arc::new(AtomicU64::new(0)),
            disconnects: Arc::new(AtomicU64::new(0)),
            messages_lost_to_disconnect: Arc::new(AtomicU64::new(0)),
        }
    }

    pub(crate) fn write_to_file(&self, client_id: &str) -> std::io::Result<()> {
        use std::io::Write;

        let content = self.report(client_id);
        let filename = format!("/tmp/client_{}_metrics.txt", client_id);
        let mut file = std::fs::File::create(&filename)?;
        file.write_all(content.as_bytes())?;

        Ok(())
    }

    fn report(&self, client_id: &str) -> String {
        let received = self.messages_received.load(Ordering::Relaxed);
        let sent = self.messages_sent.load(Ordering::Relaxed);
        let disconnects = self.disconnects.load(Ordering::Relaxed);
        let lost = self.messages_lost_to_disconnect.load(Ordering::Relaxed);

        format!(
            "\n📊 Client {} Final Metrics:\n  Messages Received:  {}\n  Messages Sent:      {}\n  Disconnects:        {}\n  Lost to Disconnect: {}\n",
            client_id, received, sent, disconnects, lost
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_starts_all_counters_at_zero() {
        let metrics = ClientMetrics::new();
        assert_eq!(metrics.messages_received.load(Ordering::Relaxed), 0);
        assert_eq!(metrics.messages_sent.load(Ordering::Relaxed), 0);
        assert_eq!(metrics.disconnects.load(Ordering::Relaxed), 0);
        assert_eq!(
            metrics.messages_lost_to_disconnect.load(Ordering::Relaxed),
            0
        );
    }

    #[test]
    fn report_renders_every_counter() {
        let metrics = ClientMetrics::new();
        metrics.messages_received.fetch_add(7, Ordering::Relaxed);
        metrics.messages_sent.fetch_add(5, Ordering::Relaxed);
        metrics.disconnects.fetch_add(3, Ordering::Relaxed);
        metrics
            .messages_lost_to_disconnect
            .fetch_add(1, Ordering::Relaxed);

        let report = metrics.report("dev-1");
        assert!(report.starts_with("\n📊 Client dev-1 Final Metrics:\n"));
        assert!(report.contains("  Messages Received:  7\n"));
        assert!(report.contains("  Messages Sent:      5\n"));
        assert!(report.contains("  Disconnects:        3\n"));
        assert!(report.ends_with("  Lost to Disconnect: 1\n"));
    }

    #[test]
    fn clone_shares_the_same_counters() {
        let metrics = ClientMetrics::new();
        let clone = metrics.clone();
        clone.messages_sent.fetch_add(2, Ordering::Relaxed);
        assert_eq!(metrics.messages_sent.load(Ordering::Relaxed), 2);
    }
}
