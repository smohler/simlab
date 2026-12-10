//! Two tiers. The statement tests always run and pin the Postgres dialect — if a `?N`
//! placeholder or an `INSERT OR REPLACE` is ever written, the query fails at runtime against
//! a server nobody has in `just test`.
//!
//! The round-trip tests need a real server and SKIP when `TEST_POSTGRES_URL` is unset, so
//! `just test` stays docker-free. To run them:
//!
//! ```text
//! docker run -d --name pg -e POSTGRES_USER=simlab -e POSTGRES_PASSWORD=simlab \
//!   -e POSTGRES_DB=simlab -p 5433:5432 postgres:16-alpine
//! TEST_POSTGRES_URL=postgres://simlab:simlab@127.0.0.1:5433/simlab cargo test -p database
//! ```

use super::*;

fn url() -> Option<String> {
    std::env::var("TEST_POSTGRES_URL").ok()
}

/// Process- and tag-scoped: the live tests share one database and run concurrently.
fn client(tag: &str) -> String {
    format!("pg-test-{}-{}", std::process::id(), tag)
}

/// `None` means SKIPPED, and a skip reports as a pass — the printout is the only way to
/// tell, under `--nocapture`.
async fn backend() -> Option<PostgresBackend> {
    let Some(url) = url() else {
        eprintln!("SKIPPED: no TEST_POSTGRES_URL");
        return None;
    };
    let config = PostgresConfig {
        url,
        max_connections: 2,
    };
    Some(PostgresBackend::new(&config).await.expect("TEST_POSTGRES_URL is set but unusable"))
}

#[test]
fn every_placeholder_is_dollar_numbered() {
    for sql in [UPSERT_CLIENT, UPSERT_CAPABILITIES] {
        assert!(sql.contains("$1"), "{sql} has no $1");
        assert!(!sql.contains('?'), "{sql} carries `?` placeholders");
        assert!(!sql.contains("OR REPLACE"), "{sql} carries `OR REPLACE` upsert syntax");
    }
}

#[test]
fn both_upserts_name_their_conflict_column() {
    assert!(UPSERT_CLIENT.contains("ON CONFLICT (id)"));
    assert!(UPSERT_CAPABILITIES.contains("ON CONFLICT (client_id)"));
    assert!(UPSERT_CLIENT.contains("EXCLUDED.state"), "a re-register must move the state");
}

#[tokio::test]
async fn a_state_survives_a_round_trip_through_the_server() {
    let Some(db) = backend().await else { return };
    let id = client("state");
    db.register_client(id.clone()).await.unwrap();
    assert_eq!(db.get_state(&id).await.unwrap(), Some(ClientState::AVAILABLE));
    db.set_state(&id, ClientState::PROCESSING).await.unwrap();
    assert_eq!(db.get_state(&id).await.unwrap(), Some(ClientState::PROCESSING));
}

/// The reason `UPSERT_CLIENT` exists: on Postgres a plain re-INSERT is a key violation.
#[tokio::test]
async fn registering_twice_is_not_a_key_violation() {
    let Some(db) = backend().await else { return };
    let id = client("twice");
    db.register_client(id.clone()).await.unwrap();
    db.set_state(&id, ClientState::PROCESSING).await.unwrap();
    db.register_client(id.clone()).await.unwrap();
    assert_eq!(
        db.get_state(&id).await.unwrap(),
        Some(ClientState::AVAILABLE),
        "a re-register resets the state rather than failing"
    );
}

#[tokio::test]
async fn capabilities_round_trip_and_are_searchable_by_operation() {
    let Some(db) = backend().await else { return };
    let id = client("caps");
    db.register_client(id.clone()).await.unwrap();
    let caps = DeviceCapabilities {
        device_type: "sim-multi-short".to_string(),
        operations: vec![Operation::Transfer],
    };
    db.set_capabilities(&id, caps).await.unwrap();
    let hits = db.get_clients_by_operation(Operation::Transfer).await.unwrap();
    assert!(hits.contains(&id), "{id} does not answer for transfer");
}

/// What an in-process store cannot do: a second connection sees the first one's writes.
#[tokio::test]
async fn a_second_pool_sees_the_first_pools_writes() {
    let Some(first) = backend().await else { return };
    let id = client("shared");
    first.register_client(id.clone()).await.unwrap();
    let second = backend().await.unwrap();
    assert_eq!(second.get_state(&id).await.unwrap(), Some(ClientState::AVAILABLE));
}

/// An unusable URL is an error, which is what `main::postgres_backend` turns into a named
/// panic. Malformed rather than merely unreachable: sqlx retries a refused connection until
/// its 30s acquire timeout, and that is 30s on every test run.
#[tokio::test]
async fn an_unusable_url_is_an_error_not_a_silent_downgrade() {
    let config = PostgresConfig {
        url: "not-a-database-url".to_string(),
        max_connections: 1,
    };
    assert!(PostgresBackend::new(&config).await.is_err());
}

#[test]
fn the_startup_line_carries_no_password() {
    let out = redacted("postgres://simlab:hunter2@db:5432/simlab");
    assert_eq!(out, "postgres://***@db:5432/simlab");
    assert!(!out.contains("hunter2"));
}

#[test]
fn a_url_without_credentials_is_left_alone() {
    assert_eq!(redacted("postgres://db:5432/simlab"), "postgres://db:5432/simlab");
}
