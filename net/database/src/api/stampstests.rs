// Unit tests for api/stamps.rs, in a child module so stamps.rs stays short.

//! What these pin is the LEVEL of a log line, deliberately (S-154): a stamp write is the only
//! observable evidence hop 3 of a cloud run happened — Postgres runs `log_statement=none`, so
//! it cannot report a successful write — and at DEBUG under the fleet's `RUST_LOG=info` that
//! evidence did not exist. So the subscriber is built as `shared::logging::init_logging` builds
//! the real one with `RUST_LOG` unset: `EnvFilter::new("info")`, or DEBUG would pass too.

use super::*;
use crate::traits::DbResult;
use axum::body::{Body, to_bytes};
use axum::http::Request;
use shared::models::operation::Operation;
use shared::state_db::{ClientState, DeviceCapabilities};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

/// The log capture (moved out to keep this file under 250 lines; behaviour-preserving apart
/// from the global-subscriber fix documented there).
#[path = "capture.rs"]
mod capture;
use capture::at_info;

/// A stamps-capable backend, which no shipping non-Postgres one is: `InMemoryBackend` REFUSES
/// stamps on purpose (S-100), and a refusal short-circuits the handler before it logs.
#[derive(Default)]
struct Stamping(Mutex<Vec<Stamp>>);

#[async_trait::async_trait]
impl DatabaseBackend for Stamping {
    /// An upsert on `task_id`, like the Postgres statement — the log line is the per-transition
    /// ledger precisely because the table keeps one row per task.
    async fn put_stamp(&self, stamp: Stamp) -> DbResult<()> {
        let mut rows = self.0.lock().unwrap();
        match rows.iter_mut().find(|row| row.task_id == stamp.task_id) {
            Some(row) => *row = stamp,
            None => rows.push(stamp),
        }
        Ok(())
    }

    async fn get_stamps(&self, workflow_id: &str) -> DbResult<Vec<Stamp>> {
        let rows = self.0.lock().unwrap();
        Ok(rows.iter().filter(|row| row.workflow_id == workflow_id).cloned().collect())
    }

    async fn workflows(&self) -> DbResult<Vec<String>> {
        let mut ids: Vec<String> = self.0.lock().unwrap().iter().map(|r| r.workflow_id.clone()).collect();
        ids.sort();
        ids.dedup();
        Ok(ids)
    }

    // Unreachable from `stamp_routes`; present only because the trait declares them.
    async fn register_client(&self, _id: String) -> DbResult<()> {
        Ok(())
    }
    async fn set_state(&self, _id: &str, _state: ClientState) -> DbResult<()> {
        Ok(())
    }
    async fn get_state(&self, _id: &str) -> DbResult<Option<ClientState>> {
        Ok(None)
    }
    async fn set_capabilities(&self, _id: &str, _caps: DeviceCapabilities) -> DbResult<()> {
        Ok(())
    }
    async fn get_clients_by_operation(&self, _op: Operation) -> DbResult<Vec<String>> {
        Ok(vec![])
    }
    async fn health_check(&self) -> DbResult<()> {
        Ok(())
    }
}

fn backend() -> Arc<dyn DatabaseBackend> {
    Arc::new(Stamping::default())
}

fn router(backend: &Arc<dyn DatabaseBackend>) -> Router {
    Router::new().merge(stamp_routes()).with_state(backend.clone())
}

fn stamp(task_id: &str, status: &str) -> String {
    format!(
        "{{\"task_id\":\"{task_id}\",\"workflow_id\":\"simtile-greedy-42\",\
         \"device\":\"sim-device-1\",\"op\":\"wait\",\"submitted\":null,\"started\":null,\
         \"ended\":null,\"status\":\"{status}\",\"experiment\":1}}"
    )
}

async fn post(router: Router, uri: &str, body: String) -> StatusCode {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body));
    router.oneshot(request.unwrap()).await.unwrap().status()
}

async fn get(router: Router, uri: &str) -> (StatusCode, String) {
    let request = Request::builder().method("GET").uri(uri).body(Body::empty());
    let response = router.oneshot(request.unwrap()).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 65536).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

/// One line per write, naming the task id, at the level the fleet actually runs — that IS
/// S-154's check, and the count is what makes the log usable as a transition ledger.
#[tokio::test]
async fn every_stamp_write_leaves_one_line_naming_its_task_at_info() {
    let db = backend();
    let (log, _guard) = at_info();

    for status in ["submitted", "running", "completed"] {
        assert_eq!(post(router(&db), "/stamps", stamp("op7", status)).await, StatusCode::OK);
    }

    let text = log.text();
    let lines: Vec<&str> = text.lines().filter(|l| l.contains("op7")).collect();
    assert_eq!(lines.len(), 3, "3 transitions, {} lines: {:#?}", lines.len(), lines);
    for line in &lines {
        assert!(line.contains("INFO"), "not at info: {line}");
        assert!(line.contains("Stamp recorded"), "{line}");
    }
}

/// The write is still an upsert, so three transitions of one task are one row. The log is
/// the per-transition ledger the table cannot be.
#[tokio::test]
async fn the_three_lines_describe_one_upserted_row() {
    let db = backend();

    for status in ["submitted", "running", "completed"] {
        post(router(&db), "/stamps", stamp("op7", status)).await;
    }
    let (status, body) = get(router(&db), "/workflows/simtile-greedy-42/stamps").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.matches("\"task_id\"").count(), 1, "an upsert appended: {body}");
    assert!(body.contains("completed"), "the last transition did not win: {body}");
}

/// Hop 4 — reading a workflow's stamps back — is observable too, and names the workflow it
/// was asked for.
#[tokio::test]
async fn reading_a_workflows_stamps_back_is_visible_at_info_as_well() {
    let db = backend();
    post(router(&db), "/stamps", stamp("op7", "completed")).await;
    let (log, _guard) = at_info();

    get(router(&db), "/workflows/simtile-greedy-42/stamps").await;

    let text = log.text();
    assert!(text.contains("simtile-greedy-42"), "the read left no line: {text:?}");
    assert!(text.contains("INFO"), "not at info: {text:?}");
}

/// What makes the line countable: a write the backend refused leaves none, so the count of
/// "Stamp recorded" lines is the number of transitions that landed, not the number attempted.
#[tokio::test]
async fn a_refused_write_is_not_reported_as_a_recorded_stamp() {
    let db: Arc<dyn DatabaseBackend> = Arc::new(crate::backends::InMemoryBackend::new());
    let (log, _guard) = at_info();

    let status = post(router(&db), "/stamps", stamp("op7", "completed")).await;

    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "a refusal was reported as stored");
    assert!(!log.text().contains("Stamp recorded"), "claimed a write that failed: {}", log.text());
}

/// The other half of the fix, and the one a bare `TraceLayer::new_for_http()` loses: the
/// request itself is traced at INFO, so a route with no handler log of its own is still
/// visible. `net/server` has had this since it was written; this service had not.
#[tokio::test]
async fn the_request_layer_traces_at_info_and_not_at_debug() {
    let db = backend();
    let (log, _guard) = at_info();

    post(crate::logging::traced(router(&db)), "/stamps", stamp("op7", "running")).await;

    let text = log.text();
    assert!(text.contains("POST"), "the trace layer logged nothing at info: {text:?}");
    assert!(text.contains("/stamps"), "{text:?}");
}

/// `GET /workflows` names each workflow holding a stamp once, sorted: the fleet's teardown
/// archives every one, so a run that used a fleet someone else brought up is not lost with it.
#[tokio::test]
async fn the_workflow_list_names_each_stamped_workflow_once() {
    let db = backend();
    assert_eq!(get(router(&db), "/workflows").await, (StatusCode::OK, "[]".to_string()));
    let other = stamp("op1", "completed").replace("simtile-greedy-42", "simtile-edf-1");
    for body in [stamp("op7", "running"), stamp("op8", "completed"), other] {
        post(router(&db), "/stamps", body).await;
    }
    let listed = (StatusCode::OK, r#"["simtile-edf-1","simtile-greedy-42"]"#.to_string());
    assert_eq!(get(router(&db), "/workflows").await, listed);
}
