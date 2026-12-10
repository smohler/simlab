use crate::models::workflow::status::Stamp;
use crate::state_db::{ClientState, StateDatabase, StateDbResult};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct SetStateRequest {
    state: ClientState,
}

/// HTTP client for the remote database service: `PUT /clients/{id}/state` and
/// `POST /stamps`, the two writes the queue server and the device state link make.
#[derive(Clone)]
pub struct DatabaseClient {
    base_url: String,
    client: reqwest::Client,
}

impl DatabaseClient {
    pub fn new(base_url: String) -> Self {
        Self {
            base_url,
            client: reqwest::Client::new(),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }
}

#[async_trait]
impl StateDatabase for DatabaseClient {
    /// S-102b: the fleet's only durable stamp writer. `error_for_status` is what surfaces the
    /// database service's own refusal — a write it could not store answers 500 rather than
    /// 200, so the run says so instead of quietly recording nothing.
    async fn put_stamp(&self, stamp: Stamp) -> StateDbResult<()> {
        self.client
            .post(self.url("/stamps"))
            .json(&stamp)
            .send()
            .await
            .map_err(|e| format!("Request failed: {}", e))?
            .error_for_status()
            .map_err(|e| format!("HTTP error: {}", e))?;
        Ok(())
    }

    async fn set_state(&self, client_id: &str, state: ClientState) -> StateDbResult<()> {
        self.client
            .put(self.url(&format!("/clients/{}/state", client_id)))
            .json(&SetStateRequest { state })
            .send()
            .await
            .map_err(|e| format!("Request failed: {}", e))?
            .error_for_status()
            .map_err(|e| format!("HTTP error: {}", e))?;
        Ok(())
    }
}

#[path = "db_client_test.rs"]
mod db_client_test;
