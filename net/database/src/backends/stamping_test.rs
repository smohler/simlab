//! Same two tiers as `postgres_test.rs`: the statement tests always run, the round trips SKIP
//! without `TEST_POSTGRES_URL` so `just test` stays docker-free.

use super::*;
use crate::backends::PostgresBackend;
use crate::config::PostgresConfig;
use crate::traits::DatabaseBackend;
use shared::models::workflow::status::TaskStatus;

/// One run, in the epoch milliseconds `transport::Cloud` mints (S-138). Fixed, so a round trip
/// can assert the value came back rather than merely that something did.
const ATTEMPT: i64 = 1_757_000_000_000;

fn stamp(task: &str, workflow: &str) -> Stamp {
    Stamp {
        task_id: task.to_string(),
        workflow_id: workflow.to_string(),
        device: Some("sim-device-1".to_string()),
        op: Some("transfer".to_string()),
        experiment: Some(3),
        attempt: Some(ATTEMPT),
        policy: None,
        submitted: Some("2026-09-02T10:00:00Z".to_string()),
        started: None,
        ended: None,
        status: "pending".to_string(),
    }
}

/// A submission of `task` on a LATER run of the same workflow: identical id, everything else
/// the way `Cloud` posts it, and the one field that says which run.
fn resubmitted(task: &str, workflow: &str, attempt: i64) -> Stamp {
    Stamp { attempt: Some(attempt), ..stamp(task, workflow) }
}

/// The completion the device's own transition writes: keyed by task id, carrying no attempt.
/// That is the write that has to be resolved onto a run rather than onto a task.
fn finished(task: &str, workflow: &str) -> Stamp {
    let mut done = Stamp::new(task, workflow, TaskStatus::Completed);
    done.started = Some("2026-09-02T10:00:05Z".to_string());
    done.ended = Some("2026-09-02T10:00:41Z".to_string());
    done
}

async fn backend() -> Option<PostgresBackend> {
    let Some(url) = std::env::var("TEST_POSTGRES_URL").ok() else {
        eprintln!("SKIPPED: no TEST_POSTGRES_URL");
        return None;
    };
    let config = PostgresConfig {
        url,
        max_connections: 2,
    };
    Some(PostgresBackend::new(&config).await.expect("TEST_POSTGRES_URL is set but unusable"))
}

fn workflow(tag: &str) -> String {
    format!("wf-{}-{}", std::process::id(), tag)
}

#[test]
fn the_upsert_is_postgres_dialect_and_names_its_conflict_column() {
    assert!(UPSERT_STAMP.contains("$11::BIGINT"), "eleven columns, eleven placeholders");
    assert!(!UPSERT_STAMP.contains('?'), "carries `?` placeholders");
    assert!(UPSERT_STAMP.contains("ON CONFLICT (task_id, attempt)"));
}

/// S-138: `(task_id, attempt)`, and the unique index the conflict target infers has to exist —
/// `ON CONFLICT` over columns with no unique index is a runtime error, not a plan B. The old
/// single-column key has to go in the same breath, or the second run cannot insert at all.
#[test]
fn the_row_identity_is_the_task_and_its_run() {
    assert!(!CREATE_STAMPS_TABLE.contains("PRIMARY KEY"), "the index is the identity now");
    assert!(STAMPS_IDENTITY.contains("UNIQUE INDEX IF NOT EXISTS stamps_task_attempt"));
    assert!(STAMPS_IDENTITY.contains("(task_id, attempt)"), "{STAMPS_IDENTITY}");
    assert!(DROP_TASK_PKEY.contains("DROP CONSTRAINT IF EXISTS stamps_pkey"));
}

/// The attempt reaches an EARLIER volume's table the only way it can, and it cannot be NULL
/// there: a unique index counts NULLs as distinct, so one task id could hold unlimited
/// unnumbered rows and `MAX(attempt)` would never see them.
#[test]
fn the_attempt_column_is_migrated_and_never_null() {
    assert!(!CREATE_STAMPS_TABLE.contains("attempt"), "then the ALTER is the only path");
    assert!(ADD_ATTEMPT_COLUMN.contains("ADD COLUMN IF NOT EXISTS attempt BIGINT"));
    assert!(ADD_ATTEMPT_COLUMN.contains("NOT NULL DEFAULT 0"), "{ADD_ATTEMPT_COLUMN}");
}

/// A thin write carries no attempt and must not invent one: it lands on the attempt already
/// stored for that task id, which is the run that submitted it. `0` only when no submission was
/// ever recorded, and then the row says so instead of impersonating a run.
#[test]
fn a_write_without_an_attempt_joins_the_one_already_stored() {
    let resolved = "COALESCE($11::BIGINT, (SELECT MAX(attempt) FROM stamps WHERE task_id = $1), 0)";
    assert!(UPSERT_STAMP.contains(resolved), "{UPSERT_STAMP}");
}

/// One row per workflow, whatever its attempts: the list is what `--down` archives by.
#[test]
fn the_workflow_list_is_distinct_and_ordered() {
    assert!(SELECT_WORKFLOWS.contains("SELECT DISTINCT workflow_id FROM stamps"), "{SELECT_WORKFLOWS}");
    assert!(SELECT_WORKFLOWS.ends_with("ORDER BY workflow_id"), "{SELECT_WORKFLOWS}");
}

/// The read is the other half of the fix: two runs of one config share a `workflow_id`, so
/// without the restriction it answers with rows this run overwrote, rows it never reached, and
/// times the previous run stamped — all indistinguishable from its own.
#[test]
fn the_read_takes_the_latest_attempt_of_that_workflow() {
    let latest = "AND attempt = (SELECT MAX(attempt) FROM stamps WHERE workflow_id = $1)";
    assert!(SELECT_BY_WORKFLOW.contains(latest), "{SELECT_BY_WORKFLOW}");
    assert!(SELECT_BY_WORKFLOW.contains("ORDER BY task_id"), "the guest's read orders the same");
}

/// The one thing a partial write must not do: blank a column it no longer knows.
#[test]
fn every_optional_column_is_coalesced_and_status_is_not() {
    for column in ["device", "op", "experiment", "policy", "submitted", "started", "ended"] {
        let clause = format!("COALESCE(EXCLUDED.{column}, stamps.{column})");
        assert!(UPSERT_STAMP.contains(&clause), "{column} is overwritable: {UPSERT_STAMP}");
    }
    assert!(UPSERT_STAMP.contains("status = EXCLUDED.status"), "status must move");
}

/// S-102c's column has to reach a table an EARLIER run created: `CREATE TABLE IF NOT EXISTS`
/// is a no-op against the volume that already holds S-102b's rows, so the migration is the
/// only thing that adds it. Without `IF NOT EXISTS` on the ALTER, every restart would error.
#[test]
fn the_experiment_column_is_migrated_onto_an_existing_table() {
    assert!(!CREATE_STAMPS_TABLE.contains("experiment"), "then the ALTER is the only path");
    assert!(ADD_EXPERIMENT_COLUMN.contains("ADD COLUMN IF NOT EXISTS experiment"));
}

/// S-157's column, on the same volume and the same terms as S-102c's and S-138's. Nullable,
/// unlike `attempt`: nothing keys or filters on it, and NULL is the honest answer for a row
/// written before a fleet could be switched mid-run.
#[test]
fn the_policy_column_is_migrated_and_may_be_null() {
    assert!(!CREATE_STAMPS_TABLE.contains("policy"), "then the ALTER is the only path");
    assert!(ADD_POLICY_COLUMN.contains("ADD COLUMN IF NOT EXISTS policy TEXT"));
    assert!(!ADD_POLICY_COLUMN.contains("NOT NULL"), "{ADD_POLICY_COLUMN}");
}

/// The read has to hand the policy back, or a switched run's rows are on the volume and
/// unreachable — which is indistinguishable from never having stamped them.
#[test]
fn the_read_returns_the_policy_that_ordered_each_task() {
    assert!(SELECT_BY_WORKFLOW.contains("policy"), "{SELECT_BY_WORKFLOW}");
}

/// The whole point of the column: the row says which experiment asked, and a thin later
/// write does not take it away.
#[tokio::test]
async fn the_experiment_survives_a_later_thin_write() {
    let Some(db) = backend().await else { return };
    let wf = workflow("exp");
    db.put_stamp(stamp("task-c", &wf)).await.unwrap();
    let mut thin = Stamp::new("task-c", &wf, TaskStatus::Completed);
    thin.ended = Some("2026-09-02T10:00:41Z".to_string());
    db.put_stamp(thin).await.unwrap();

    let stored = db.get_stamps(&wf).await.unwrap();
    assert_eq!(stored[0].experiment, Some(3), "the experiment was blanked: {stored:?}");
}

#[tokio::test]
async fn a_stamp_round_trips_and_is_found_by_its_workflow() {
    let Some(db) = backend().await else { return };
    let wf = workflow("round");
    let written = stamp("task-a", &wf);
    db.put_stamp(written.clone()).await.unwrap();
    assert_eq!(db.get_stamps(&wf).await.unwrap(), vec![written]);
    assert!(db.get_stamps("no-such-workflow").await.unwrap().is_empty());
    assert!(db.workflows().await.unwrap().contains(&wf), "a stamped workflow is listed");
}

/// S-102b writes the completion keyed by `task_id` alone, so this is the shape that matters:
/// a later, thinner write moves status and the new timestamp and keeps the device.
#[tokio::test]
async fn a_later_partial_write_keeps_what_it_does_not_carry() {
    let Some(db) = backend().await else { return };
    let wf = workflow("partial");
    db.put_stamp(stamp("task-b", &wf)).await.unwrap();

    db.put_stamp(Stamp {
        task_id: "task-b".to_string(),
        workflow_id: wf.clone(),
        device: None,
        op: None,
        experiment: None,
        attempt: None,
        policy: None,
        submitted: None,
        started: Some("2026-09-02T10:00:05Z".to_string()),
        ended: Some("2026-09-02T10:00:41Z".to_string()),
        status: "completed".to_string(),
    })
    .await
    .unwrap();

    let stored = db.get_stamps(&wf).await.unwrap();
    assert_eq!(stored.len(), 1, "one task, one row: {stored:?}");
    assert_eq!(stored[0].device.as_deref(), Some("sim-device-1"), "device blanked");
    assert_eq!(stored[0].op.as_deref(), Some("transfer"), "op blanked");
    assert_eq!(stored[0].submitted.as_deref(), Some("2026-09-02T10:00:00Z"));
    assert_eq!(stored[0].ended.as_deref(), Some("2026-09-02T10:00:41Z"));
    assert_eq!(stored[0].status, "completed");
}

/// S-138's first failure: attempt 1 FINISHED the task, attempt 2 only submitted it, and the read
/// answered with attempt 1's `started`/`ended` — so a killed, refused or abandoned second run
/// reported the previous run's durations as its own. A new attempt is a new row, and the times it
/// never stamped are absent rather than inherited. Task ids are the real shape, `<workflow>-op<n>`,
/// which also keeps one suite run's rows out of the next one's.
#[tokio::test]
async fn a_re_run_reports_no_times_it_did_not_stamp() {
    let Some(db) = backend().await else { return };
    let wf = workflow("rerun");
    let task = format!("{wf}-op0");
    db.put_stamp(stamp(&task, &wf)).await.unwrap();
    db.put_stamp(finished(&task, &wf)).await.unwrap();
    db.put_stamp(resubmitted(&task, &wf, ATTEMPT + 90_000)).await.unwrap();

    let stored = db.get_stamps(&wf).await.unwrap();
    assert_eq!(stored.len(), 1, "the read mixes two runs: {stored:?}");
    assert_eq!(stored[0].attempt, Some(ATTEMPT + 90_000), "{stored:?}");
    assert_eq!(stored[0].started, None, "attempt 1's start, on attempt 2's row");
    assert_eq!(stored[0].ended, None, "attempt 1's finish, on attempt 2's row");
}

/// The second failure: the re-run was SHORTER — a different scheduler, a smaller facility, a kill
/// — so attempt 1's `op1..opN` sat on the table under the same `workflow_id` and were answered as
/// this run's tasks. A one-task run then read as a three-task one, and every aggregate over it.
#[tokio::test]
async fn a_shorter_re_run_does_not_answer_with_tasks_it_never_submitted() {
    let Some(db) = backend().await else { return };
    let wf = workflow("shorter");
    for op in 0..3 {
        db.put_stamp(stamp(&format!("{wf}-op{op}"), &wf)).await.unwrap();
    }
    db.put_stamp(resubmitted(&format!("{wf}-op0"), &wf, ATTEMPT + 90_000)).await.unwrap();

    let stored = db.get_stamps(&wf).await.unwrap();
    let ids: Vec<String> = stored.iter().map(|s| s.task_id.clone()).collect();
    assert_eq!(ids, vec![format!("{wf}-op0")], "op1 and op2 are attempt 1's: {stored:?}");
}

/// The thin transitions name no run, so the store resolves one: a completion lands on the LATEST
/// attempt of its task id, which is by construction the run that submitted it. Keyed by task id
/// alone it landed on whichever row the old primary key held — attempt 1's — which is how a
/// finished second run could leave attempt 2 looking as though it never ran.
#[tokio::test]
async fn a_thin_completion_lands_on_the_run_that_submitted_it() {
    let Some(db) = backend().await else { return };
    let wf = workflow("thin");
    let task = format!("{wf}-op0");
    db.put_stamp(stamp(&task, &wf)).await.unwrap();
    db.put_stamp(resubmitted(&task, &wf, ATTEMPT + 90_000)).await.unwrap();
    db.put_stamp(finished(&task, &wf)).await.unwrap();

    let stored = db.get_stamps(&wf).await.unwrap();
    assert_eq!(stored.len(), 1, "one task, one row per run: {stored:?}");
    assert_eq!(stored[0].attempt, Some(ATTEMPT + 90_000), "landed on attempt 1: {stored:?}");
    assert_eq!(stored[0].ended.as_deref(), Some("2026-09-02T10:00:41Z"));
}
