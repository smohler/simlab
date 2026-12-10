//! Where a device's `StateUpdate` goes over HTTP (S-156).
//!
//! It went nowhere. `send` matched `TaskResult` and returned `Ok(())` for everything else,
//! so a device reported PROCESSING and AVAILABLE at exactly the right moments, was told the
//! report succeeded, and the `clients` table never moved — every device read AVAILABLE for
//! the whole run, including the six that were mid-task.
//!
//! Its own file because `client.rs` is at 297 of the 250-line target, and because this is
//! where the routing decision belongs: each transport delivers a message to whatever owns
//! it. NATS publishes `StateUpdate` and the server relays it to the state service; HTTP has
//! no relay to publish to — the queue server's API has no state route at all — so it PUTs
//! the same message to the same service directly.

use crate::db_client::DatabaseClient;
use crate::state_db::{ClientState, StateDatabase};

/// The fleet's own state service, matching `net/client/src/registry.rs` and
/// `heartbeat.rs`: those two already talk to it directly, so a device state is not a new
/// dependency, only a third fact sent down an established one.
const DEFAULT_DATABASE_URL: &str = "http://database:9090";

/// A device's link to the store that answers "what is this instrument doing".
#[derive(Clone)]
pub(crate) struct StateLink(DatabaseClient);

impl StateLink {
    /// Built at transport construction, not per report: `reqwest::Client` owns the connection
    /// pool, and a fresh one per state change would open a new connection per task.
    pub(crate) fn from_env() -> Self {
        Self::new(std::env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.into()))
    }

    /// Split from the env read so a test can point a link at a closed port without setting a
    /// process-global the other async tests would race on.
    pub(crate) fn new(url: String) -> Self {
        Self(DatabaseClient::new(url))
    }

    /// Errors propagate. The caller (`connect.rs`) already logs a failed report and carries
    /// on, which is the right severity — a device that could not say it was busy is still
    /// busy — but it needs to be TOLD, and `Ok(())` is what hid this for the whole epic.
    pub(crate) async fn report(
        &self,
        device_id: &str,
        state: ClientState,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        self.0.set_state(device_id, state).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default has to be the fleet's service name, or a device deployed without an
    /// explicit `DATABASE_URL` reports into nothing — which is the failure this file fixes,
    /// wearing a different hat.
    #[test]
    fn the_default_state_service_is_the_fleets_own() {
        assert_eq!(DEFAULT_DATABASE_URL, "http://database:9090");
    }

    /// A link is built from whatever env holds at construction, and building one must not
    /// require the service to exist — a device that cannot reach the database still runs.
    #[test]
    fn a_link_is_built_without_reaching_the_service() {
        let link = StateLink::from_env();
        drop(link.clone());
    }

    /// An unreachable state service is an error, never a silent success. The whole defect
    /// S-156 fixes was a report that returned `Ok(())` having gone nowhere.
    #[tokio::test]
    async fn an_unreachable_service_is_reported_as_a_failure() {
        let link = StateLink::new("http://127.0.0.1:1".to_string());
        let sent = link.report("sim-device-1", ClientState::PROCESSING).await;
        assert!(sent.is_err(), "a report into a closed port claimed to land");
    }
}
