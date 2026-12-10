//! Same two tiers as `stamping_test.rs`: the statement tests always run, the round trips SKIP
//! without `TEST_POSTGRES_URL` so `just test` stays docker-free.

use super::*;
use crate::backends::PostgresBackend;
use crate::config::PostgresConfig;
use crate::traits::DatabaseBackend;

fn beat(client: &str, reported_ms: u64, poll: Option<PollStatus>) -> DeviceBeat {
    DeviceBeat {
        client_id: client.to_string(),
        beat: Heartbeat { reported_ms, poll },
    }
}

async fn backend() -> Option<PostgresBackend> {
    let Some(url) = std::env::var("TEST_POSTGRES_URL").ok() else {
        eprintln!("SKIPPED: no TEST_POSTGRES_URL");
        return None;
    };
    let config = PostgresConfig { url, max_connections: 2 };
    Some(PostgresBackend::new(&config).await.expect("TEST_POSTGRES_URL is set but unusable"))
}

fn device(tag: &str) -> String {
    format!("beat-{}-{}", std::process::id(), tag)
}

#[test]
fn the_upsert_is_postgres_dialect_and_names_its_conflict_column() {
    assert!(UPSERT_BEAT.contains("$4"), "four columns, four placeholders");
    assert!(!UPSERT_BEAT.contains('?'), "carries `?` placeholders");
    assert!(UPSERT_BEAT.contains("ON CONFLICT (client_id)"));
}

/// The contrast with `stamping.rs`: a heartbeat is a snapshot, so NOTHING is coalesced. A
/// preserved `poll_last_ms` would show a reader a poll time the device stopped claiming —
/// which is precisely the stuck loop this table exists to expose.
#[test]
fn no_column_is_coalesced() {
    assert!(!UPSERT_BEAT.contains("COALESCE"), "a stale poll would survive: {UPSERT_BEAT}");
    for column in ["reported_ms", "poll_last_ms", "poll_interval_ms"] {
        assert!(UPSERT_BEAT.contains(&format!("{column} = EXCLUDED.{column}")), "{column}");
    }
}

/// A device reporting before its registration lands is alive, and a foreign key would reject
/// the report and make it look dead.
#[test]
fn a_heartbeat_does_not_wait_for_a_registration() {
    assert!(!CREATE_HEARTBEATS_TABLE.contains("FOREIGN KEY"));
    assert!(CREATE_HEARTBEATS_TABLE.contains("client_id TEXT PRIMARY KEY"), "one row per device");
}

/// Null poll columns must come back as `None`, not as a zeroed `PollStatus` — `last_ms: 0`
/// means "never polled" and reads as `Stuck`, so the decode would fault a pushed transport.
#[test]
fn a_row_with_no_poll_decodes_as_no_poll() {
    let pushed = into_beat(("dev".to_string(), 42, None, None));
    assert_eq!(pushed.beat.poll, None);
    let half = into_beat(("dev".to_string(), 42, Some(7), None));
    assert_eq!(half.beat.poll, None, "half a pair is not a poll status");
}

#[tokio::test]
async fn a_heartbeat_round_trips_with_its_poll() {
    let Some(db) = backend().await else { return };
    let id = device("round");
    let written = beat(&id, 1_700_000_000_000, Some(PollStatus { last_ms: 1_699_999_999_000, interval_ms: 250 }));
    db.put_heartbeat(written.clone()).await.unwrap();

    let all = db.get_heartbeats().await.unwrap();
    let found = all.iter().find(|b| b.client_id == id).expect("the row we just wrote: {all:?}");
    assert_eq!(found, &written);
}

/// The write a stuck device makes over and over: `reported_ms` advances, `poll_last_ms` does
/// not. If the upsert kept either one from moving, the two failures would be indistinguishable.
#[tokio::test]
async fn a_second_report_replaces_the_first_wholly() {
    let Some(db) = backend().await else { return };
    let id = device("replace");
    let stuck_at = 1_700_000_000_000;
    db.put_heartbeat(beat(&id, stuck_at, Some(PollStatus { last_ms: stuck_at, interval_ms: 250 })))
        .await
        .unwrap();
    db.put_heartbeat(beat(&id, stuck_at + 60_000, Some(PollStatus { last_ms: stuck_at, interval_ms: 250 })))
        .await
        .unwrap();

    let all = db.get_heartbeats().await.unwrap();
    let found = all.iter().find(|b| b.client_id == id).expect("one row");
    assert_eq!(found.beat.reported_ms, stuck_at + 60_000, "the report did not advance");
    assert_eq!(found.beat.poll.unwrap().last_ms, stuck_at, "the poll must NOT have advanced");
    assert_eq!(
        found.beat.verdict(stuck_at + 60_000, shared::liveness::DEFAULT_SILENT_AFTER_MS),
        shared::liveness::Liveness::Stuck,
        "a reporting device with a frozen poll loop reads Stuck",
    );
}
