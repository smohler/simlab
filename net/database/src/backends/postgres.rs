//! The Postgres backend (S-100), the one this service runs: it survives a container restart,
//! and it holds the stamps and heartbeats tables. The client and capability DDL and the
//! state column mapping live in `rows.rs`.

use crate::backends::rows::{
    CREATE_CAPABILITIES_TABLE, CREATE_CLIENTS_TABLE, log_state_persisted, state_str,
};
#[cfg(test)]
use crate::backends::rows::{matching_clients, parse_state};
use crate::backends::{beating, stamping};
use crate::config::PostgresConfig;
use crate::logging::{CLIENT_REGISTERED, SERVICE};
use crate::traits::{DatabaseBackend, DbResult, Stamp};
use async_trait::async_trait;
use shared::liveness::DeviceBeat;
#[cfg(test)]
use shared::models::operation::Operation;
use shared::state_db::{ClientState, DeviceCapabilities};
use sqlx::postgres::{PgConnection, PgPool, PgPoolOptions};

const BACKEND: &str = "postgres";

/// Arbitrary but fixed: every process running `init_schema` must name the same lock.
const SCHEMA_LOCK: i64 = 4_210_001;

/// Postgres has no `INSERT OR REPLACE`; re-registering a client must not be a primary key
/// violation, so both writers name the conflicting column.
const UPSERT_CLIENT: &str = "INSERT INTO clients (id, state) VALUES ($1, $2) \
     ON CONFLICT (id) DO UPDATE SET state = EXCLUDED.state";

const UPSERT_CAPABILITIES: &str =
    "INSERT INTO capabilities (client_id, device_type, operations) VALUES ($1, $2, $3) \
     ON CONFLICT (client_id) DO UPDATE SET device_type = EXCLUDED.device_type, \
     operations = EXCLUDED.operations";

/// A Postgres URL carries the password inline, and the startup line goes to the fleet's log
/// aggregator. Everything between `//` and `@` is the credential.
pub fn redacted(url: &str) -> String {
    match (url.find("//"), url.find('@')) {
        (Some(scheme), Some(at)) if at > scheme => {
            format!("{}//***@{}", &url[..scheme], &url[at + 1..])
        }
        _ => url.to_string(),
    }
}

/// Schema setup is split across three functions because every `?` counts as a branch and
/// the whole sequence inline is CRAP 42, over the 30 the gate allows. One error mapper for
/// all of them: the caller (`main::postgres_backend`) reports the failure by name anyway.
fn schema_err(e: impl std::fmt::Display) -> crate::traits::DbError {
    format!("Failed to initialize the Postgres schema: {}", e).into()
}

/// `CREATE TABLE IF NOT EXISTS` is NOT concurrency-safe in Postgres — two connections racing
/// it collide on `pg_type`'s unique index, which is how the first run of these tests against
/// a fresh database failed and the second passed. The advisory lock serializes the racers;
/// the loser then finds the tables already there. It is held for the transaction, so it
/// releases on commit and on a panic alike.
async fn create_schema(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(SCHEMA_LOCK)
        .execute(&mut *tx)
        .await?;
    create_tables(&mut tx).await?;
    tx.commit().await
}

async fn create_tables(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    for ddl in [CREATE_CLIENTS_TABLE, CREATE_CAPABILITIES_TABLE] {
        sqlx::query(ddl).execute(&mut *conn).await?;
    }
    stamping::create_table(conn).await?;
    beating::create_table(conn).await
}

#[derive(Clone)]
pub struct PostgresBackend {
    pool: PgPool,
}

impl PostgresBackend {
    pub async fn new(config: &PostgresConfig) -> DbResult<Self> {
        let pool = PgPoolOptions::new()
            .max_connections(config.max_connections)
            .connect(&config.url)
            .await
            .map_err(|e| format!("Failed to connect to Postgres: {}", e))?;

        let backend = Self { pool };
        backend.init_schema().await?;

        Ok(backend)
    }

    async fn init_schema(&self) -> DbResult<()> {
        create_schema(&self.pool).await.map_err(schema_err)
    }
}

#[async_trait]
impl DatabaseBackend for PostgresBackend {
    async fn register_client(&self, client_id: String) -> DbResult<()> {
        sqlx::query(UPSERT_CLIENT)
            .bind(&client_id)
            .bind(state_str(ClientState::AVAILABLE))
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to register client: {}", e))?;

        tracing::debug!(
            service = SERVICE,
            client_id = %client_id,
            backend = BACKEND,
            "{} [{}] Client registered in Postgres",
            CLIENT_REGISTERED, SERVICE
        );

        Ok(())
    }

    async fn set_state(&self, client_id: &str, state: ClientState) -> DbResult<()> {
        sqlx::query(UPSERT_CLIENT)
            .bind(client_id)
            .bind(state_str(state))
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to set state: {}", e))?;

        log_state_persisted(BACKEND, client_id, state);

        Ok(())
    }

    #[cfg(test)]
    async fn get_state(&self, client_id: &str) -> DbResult<Option<ClientState>> {
        let row: Option<(String,)> = sqlx::query_as("SELECT state FROM clients WHERE id = $1")
            .bind(client_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| format!("Failed to get state: {}", e))?;

        Ok(row.map(|(stored,)| parse_state(&stored)))
    }

    async fn set_capabilities(
        &self,
        client_id: &str,
        capabilities: DeviceCapabilities,
    ) -> DbResult<()> {
        let operations_json = serde_json::to_string(&capabilities.operations)
            .map_err(|e| format!("Failed to serialize operations: {}", e))?;

        sqlx::query(UPSERT_CAPABILITIES)
            .bind(client_id)
            .bind(&capabilities.device_type)
            .bind(operations_json)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to set capabilities: {}", e))?;

        Ok(())
    }

    #[cfg(test)]
    async fn get_clients_by_operation(&self, operation: Operation) -> DbResult<Vec<String>> {
        let rows: Vec<(String, String, String)> =
            sqlx::query_as("SELECT client_id, device_type, operations FROM capabilities")
                .fetch_all(&self.pool)
                .await
                .map_err(|e| format!("Failed to get capabilities: {}", e))?;

        Ok(matching_clients(rows, operation))
    }

    async fn put_stamp(&self, stamp: Stamp) -> DbResult<()> {
        stamping::put(&self.pool, stamp).await
    }

    async fn get_stamps(&self, workflow_id: &str) -> DbResult<Vec<Stamp>> {
        stamping::by_workflow(&self.pool, workflow_id).await
    }

    async fn workflows(&self) -> DbResult<Vec<String>> {
        stamping::workflows(&self.pool).await
    }

    async fn put_heartbeat(&self, beat: DeviceBeat) -> DbResult<()> {
        beating::put(&self.pool, beat).await
    }

    #[cfg(test)]
    async fn get_heartbeats(&self) -> DbResult<Vec<DeviceBeat>> {
        beating::all(&self.pool).await
    }

    async fn health_check(&self) -> DbResult<()> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Health check failed: {}", e))?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "postgres_test.rs"]
mod postgres_test;
