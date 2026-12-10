//! S-155: the heartbeats table, Postgres only. Its own module for the same reason as
//! `stamping.rs` — `postgres.rs` is at 243 of the 250-LOC limit, and `ON CONFLICT` is
//! dialect-specific.
//!
//! One row per device, wholly replaced on each report. That is the opposite of `stamping.rs`,
//! which `COALESCE`s because a stamp is built up across a task's lifecycle: a heartbeat is a
//! snapshot, and preserving any part of an older one would let a reader see a poll time the
//! device is no longer claiming.

use crate::traits::DbResult;
use shared::liveness::DeviceBeat;
#[cfg(test)]
use shared::liveness::{Heartbeat, PollStatus};
use sqlx::postgres::{PgConnection, PgPool};

/// `poll_last_ms` and `poll_interval_ms` are null together — that is `poll: None`, a transport
/// that does not poll. No foreign key to `clients`: a heartbeat arriving before registration
/// completes is a device that is alive, and dropping it would report the opposite.
pub const CREATE_HEARTBEATS_TABLE: &str = r#"
            CREATE TABLE IF NOT EXISTS heartbeats (
                client_id TEXT PRIMARY KEY,
                reported_ms BIGINT NOT NULL,
                poll_last_ms BIGINT,
                poll_interval_ms BIGINT
            )
            "#;

const UPSERT_BEAT: &str = "INSERT INTO heartbeats \
     (client_id, reported_ms, poll_last_ms, poll_interval_ms) VALUES ($1, $2, $3, $4) \
     ON CONFLICT (client_id) DO UPDATE SET \
     reported_ms = EXCLUDED.reported_ms, \
     poll_last_ms = EXCLUDED.poll_last_ms, \
     poll_interval_ms = EXCLUDED.poll_interval_ms";

/// The read-back, test-only: no route reads heartbeats (`traits::get_heartbeats`).
#[cfg(test)]
const SELECT_ALL: &str = "SELECT client_id, reported_ms, poll_last_ms, poll_interval_ms \
     FROM heartbeats ORDER BY client_id";

#[cfg(test)]
type Row = (String, i64, Option<i64>, Option<i64>);

pub async fn create_table(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query(CREATE_HEARTBEATS_TABLE).execute(conn).await?;
    Ok(())
}

/// `reported_ms` comes from the caller (`api/beats.rs`, off THIS service's clock), never from
/// the device — see `shared::liveness::Report`.
pub async fn put(pool: &PgPool, beat: DeviceBeat) -> DbResult<()> {
    sqlx::query(UPSERT_BEAT)
        .bind(&beat.client_id)
        .bind(beat.beat.reported_ms as i64)
        .bind(beat.beat.poll.map(|p| p.last_ms as i64))
        .bind(beat.beat.poll.map(|p| p.interval_ms as i64))
        .execute(pool)
        .await
        .map_err(|e| format!("Failed to record heartbeat: {}", e))?;
    Ok(())
}

#[cfg(test)]
pub async fn all(pool: &PgPool) -> DbResult<Vec<DeviceBeat>> {
    let rows: Vec<Row> = sqlx::query_as(SELECT_ALL)
        .fetch_all(pool)
        .await
        .map_err(|e| format!("Failed to read heartbeats: {}", e))?;
    Ok(rows.into_iter().map(into_beat).collect())
}

/// A half-null poll pair reads as no poll rather than as a zero one: `PollStatus { last_ms: 0 }`
/// means "never polled", which `fresh_at` calls stale, so inventing it would report a pushed
/// transport as `Stuck`.
#[cfg(test)]
fn into_beat(row: Row) -> DeviceBeat {
    let (client_id, reported_ms, last_ms, interval_ms) = row;
    let poll = last_ms.zip(interval_ms).map(|(last, interval)| PollStatus {
        last_ms: last as u64,
        interval_ms: interval as u64,
    });
    DeviceBeat {
        client_id,
        beat: Heartbeat { reported_ms: reported_ms as u64, poll },
    }
}

#[cfg(test)]
#[path = "beating_test.rs"]
mod beating_test;
