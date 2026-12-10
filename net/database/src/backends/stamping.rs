//! S-102a: the stamps table, Postgres only. Split out of `postgres.rs` (234 of the 250-LOC
//! limit before this) rather than added to it. Not in `rows.rs` with the other DDL: the
//! upsert below is dialect-specific twice over — `ON CONFLICT` plus the table-qualified
//! `stamps.device` in the update — and no other backend stores stamps at all.

use crate::traits::{DbResult, Stamp};
use sqlx::postgres::{PgConnection, PgPool};

/// `task_id` is NOT the primary key since S-138: two runs of one config mint byte-identical
/// ids (`<workflow_id>-op<n>` over a per-run counter), so identity is `(task_id, attempt)` and
/// it is carried by [`STAMPS_IDENTITY`] rather than declared here. A volume that already holds
/// the old key is migrated by [`DROP_TASK_PKEY`].
pub const CREATE_STAMPS_TABLE: &str = r#"
            CREATE TABLE IF NOT EXISTS stamps (
                task_id TEXT NOT NULL,
                workflow_id TEXT NOT NULL,
                device TEXT,
                op TEXT,
                submitted TEXT,
                started TEXT,
                ended TEXT,
                status TEXT NOT NULL
            )
            "#;

/// S-102c added `experiment`, and `CREATE TABLE IF NOT EXISTS` will NOT add a column to the
/// table an earlier run already created — the volume outlives the fleet, which is the whole
/// point of E5. So the column is also added on every start, idempotently.
const ADD_EXPERIMENT_COLUMN: &str = "ALTER TABLE stamps ADD COLUMN IF NOT EXISTS experiment BIGINT";

/// S-138's column, on the same terms as `experiment`'s and for the same reason: the volume
/// outlives the fleet, so this lands on tables three schemas old.
///
/// `NOT NULL DEFAULT 0`, not nullable — a unique index treats NULLs as distinct, so a nullable
/// attempt would let one task id hold unlimited unnumbered rows. `0` is therefore also the
/// attempt every pre-S-138 row is retrospectively part of, which sorts below any real one
/// (epoch milliseconds), so a migrated volume's history stays readable but stops winning.
const ADD_ATTEMPT_COLUMN: &str =
    "ALTER TABLE stamps ADD COLUMN IF NOT EXISTS attempt BIGINT NOT NULL DEFAULT 0";

/// S-157's column, on the same terms again. Nullable, unlike `attempt`: nothing keys or filters
/// on it, and a NULL is the honest answer for every row written before a fleet could be switched
/// — inventing the deployed policy for them would claim a provenance nobody recorded.
const ADD_POLICY_COLUMN: &str = "ALTER TABLE stamps ADD COLUMN IF NOT EXISTS policy TEXT";

/// The pre-S-138 identity, removed so a second run can insert its own row for a task id the
/// first run already stored. `IF EXISTS` because a volume created after this ticket never had
/// one; `stamps_pkey` is Postgres' own name for a table-level PRIMARY KEY on `stamps`, which is
/// deterministic precisely because [`CREATE_STAMPS_TABLE`] is what declared it.
const DROP_TASK_PKEY: &str = "ALTER TABLE stamps DROP CONSTRAINT IF EXISTS stamps_pkey";

/// What `ON CONFLICT (task_id, attempt)` infers, so the upsert still updates in place WITHIN a
/// run — the two-phase write (submit stores device and op, completion stores the times) depends
/// on that, and only the run it belongs to is now part of the key.
const STAMPS_IDENTITY: &str =
    "CREATE UNIQUE INDEX IF NOT EXISTS stamps_task_attempt ON stamps (task_id, attempt)";

/// `COALESCE(EXCLUDED.x, stamps.x)` on every optional column is what makes a partial write
/// safe: the completion transition is keyed by `task_id` and no longer knows the device, so a
/// plain `SET device = EXCLUDED.device` would blank a column that was correct. Status is the
/// one field a later write always owns.
///
/// That COALESCE was correct within one run and WRONG across two (S-138): it kept attempt 1's
/// `started`/`ended` for any task attempt 2 submitted but never finished, so a killed run, a
/// refusal or an expired patience reported the previous run's times. The conflict target now
/// names the attempt too, which makes attempt 2's row a NEW row with the NULLs it deserves.
///
/// A write with no attempt of its own — every transition after the submission — lands on the
/// LATEST attempt already stored for that task id, which is by construction the one this run
/// created. `0` only for a task whose submission never reached the store, and then it says so
/// by sorting below every real attempt rather than by pretending to be one. The `::BIGINT` is
/// not decoration: without it Postgres cannot infer the type of a bind inside COALESCE.
const UPSERT_STAMP: &str =
    "INSERT INTO stamps \
     (task_id, workflow_id, device, op, submitted, started, ended, status, experiment, policy, \
     attempt) \
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, \
     COALESCE($11::BIGINT, (SELECT MAX(attempt) FROM stamps WHERE task_id = $1), 0)) \
     ON CONFLICT (task_id, attempt) DO UPDATE SET \
     workflow_id = EXCLUDED.workflow_id, \
     device = COALESCE(EXCLUDED.device, stamps.device), \
     op = COALESCE(EXCLUDED.op, stamps.op), \
     submitted = COALESCE(EXCLUDED.submitted, stamps.submitted), \
     started = COALESCE(EXCLUDED.started, stamps.started), \
     ended = COALESCE(EXCLUDED.ended, stamps.ended), \
     experiment = COALESCE(EXCLUDED.experiment, stamps.experiment), \
     policy = COALESCE(EXCLUDED.policy, stamps.policy), \
     status = EXCLUDED.status";

/// The LATEST attempt only (S-138). Without the restriction a re-run of one config answered
/// with a mix of two: rows this run overwrote, rows it never reached (`op(K+1)..opN` from a
/// longer previous attempt), and rows carrying the previous attempt's times.
///
/// The subquery repeats `$1` rather than joining — one workflow's rows are the only candidates
/// either way, and `MAX` over them is the run that started last. An empty table answers NULL,
/// `attempt = NULL` matches nothing, and no rows is what a virgin volume should say.
const SELECT_BY_WORKFLOW: &str =
    "SELECT task_id, workflow_id, device, op, submitted, started, ended, status, experiment, \
     policy, attempt FROM stamps WHERE workflow_id = $1 \
     AND attempt = (SELECT MAX(attempt) FROM stamps WHERE workflow_id = $1) \
     ORDER BY task_id";

const SELECT_WORKFLOWS: &str = "SELECT DISTINCT workflow_id FROM stamps ORDER BY workflow_id";

type Row = (
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
    Option<i64>,
    Option<String>,
    i64,
);

/// In migration order, and it is load-bearing: the column has to exist before the index over
/// it, and the old primary key has to go before a unique index can be the identity.
pub async fn create_table(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    for statement in [CREATE_STAMPS_TABLE, ADD_EXPERIMENT_COLUMN, ADD_ATTEMPT_COLUMN,
        ADD_POLICY_COLUMN, DROP_TASK_PKEY, STAMPS_IDENTITY] {
        sqlx::query(statement).execute(&mut *conn).await?;
    }
    Ok(())
}

pub async fn put(pool: &PgPool, stamp: Stamp) -> DbResult<()> {
    sqlx::query(UPSERT_STAMP)
        .bind(&stamp.task_id)
        .bind(&stamp.workflow_id)
        .bind(&stamp.device)
        .bind(&stamp.op)
        .bind(&stamp.submitted)
        .bind(&stamp.started)
        .bind(&stamp.ended)
        .bind(&stamp.status)
        .bind(stamp.experiment.map(|e| e as i64))
        .bind(&stamp.policy)
        .bind(stamp.attempt)
        .execute(pool)
        .await
        .map_err(|e| format!("Failed to record stamp: {}", e))?;
    Ok(())
}

pub async fn by_workflow(pool: &PgPool, workflow_id: &str) -> DbResult<Vec<Stamp>> {
    let rows: Vec<Row> = sqlx::query_as(SELECT_BY_WORKFLOW)
        .bind(workflow_id)
        .fetch_all(pool)
        .await
        .map_err(|e| format!("Failed to read stamps: {}", e))?;
    Ok(rows.into_iter().map(into_stamp).collect())
}

pub async fn workflows(pool: &PgPool) -> DbResult<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(SELECT_WORKFLOWS)
        .fetch_all(pool)
        .await
        .map_err(|e| format!("Failed to list workflows: {}", e))?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

fn into_stamp(row: Row) -> Stamp {
    let (task_id, workflow_id, device, op, submitted, started, ended, status, experiment, policy,
        attempt) = row;
    Stamp {
        task_id,
        workflow_id,
        device,
        op,
        submitted,
        started,
        ended,
        status,
        experiment: experiment.map(|e| e as usize),
        policy,
        // Always `Some` on the way OUT, unlike on the way in: the column is NOT NULL, so a
        // read tells the caller which run it got, even for a row migrated in at 0.
        attempt: Some(attempt),
    }
}

#[cfg(test)]
#[path = "stamping_test.rs"]
mod stamping_test;
