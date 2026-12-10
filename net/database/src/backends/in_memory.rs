use crate::traits::{DatabaseBackend, DbResult};
use async_trait::async_trait;
use shared::liveness::DeviceBeat;
use shared::models::operation::Operation;
use shared::state_db::{ClientState, DeviceCapabilities};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// The route tests' fake: no runtime path builds one (`main::determine_backend` serves
/// postgres only), so the API is tested docker-free without a volatile store being servable.
///
/// One lock over all three tables rather than one per table: the fake has no contention to
/// avoid, and a field per table split the impl into one cohesion group per field (LCOM 3).
#[derive(Clone, Default)]
pub struct InMemoryBackend {
    tables: Arc<RwLock<Tables>>,
}

#[derive(Default)]
struct Tables {
    states: HashMap<String, ClientState>,
    capabilities: HashMap<String, DeviceCapabilities>,
    /// S-155. Implemented here, unlike stamps, so `api/beats.rs` can test the heartbeat
    /// routes without a database container.
    beats: HashMap<String, DeviceBeat>,
}

impl InMemoryBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl DatabaseBackend for InMemoryBackend {
    async fn register_client(&self, client_id: String) -> DbResult<()> {
        let mut tables = self.tables.write().await;
        tables.states.insert(client_id, ClientState::AVAILABLE);
        Ok(())
    }

    /// An upsert, as Postgres's `UPSERT_CLIENT` is: an unregistered client gets a row.
    async fn set_state(&self, client_id: &str, state: ClientState) -> DbResult<()> {
        let mut tables = self.tables.write().await;
        tables.states.insert(client_id.to_string(), state);
        Ok(())
    }

    async fn get_state(&self, client_id: &str) -> DbResult<Option<ClientState>> {
        let tables = self.tables.read().await;
        Ok(tables.states.get(client_id).copied())
    }

    async fn set_capabilities(
        &self,
        client_id: &str,
        capabilities: DeviceCapabilities,
    ) -> DbResult<()> {
        let mut tables = self.tables.write().await;
        tables.capabilities.insert(client_id.to_string(), capabilities);
        Ok(())
    }

    async fn get_clients_by_operation(&self, operation: Operation) -> DbResult<Vec<String>> {
        let tables = self.tables.read().await;
        Ok(tables
            .capabilities
            .iter()
            .filter(|(_, cap)| cap.operations.contains(&operation))
            .map(|(id, _)| id.clone())
            .collect())
    }

    async fn put_heartbeat(&self, beat: DeviceBeat) -> DbResult<()> {
        let mut tables = self.tables.write().await;
        tables.beats.insert(beat.client_id.clone(), beat);
        Ok(())
    }

    /// Sorted, matching Postgres's `ORDER BY client_id`: a `HashMap` iterates arbitrarily, and
    /// a caller that got a stable order from one backend would depend on it from both.
    async fn get_heartbeats(&self) -> DbResult<Vec<DeviceBeat>> {
        let tables = self.tables.read().await;
        let mut all: Vec<DeviceBeat> = tables.beats.values().cloned().collect();
        all.sort_by(|a, b| a.client_id.cmp(&b.client_id));
        Ok(all)
    }

    async fn health_check(&self) -> DbResult<()> {
        Ok(())
    }
}

#[path = "in_memory_test.rs"]
mod in_memory_test;
