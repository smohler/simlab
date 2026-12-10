// Unit tests for database/src/api.rs. In a child module so api.rs stays inside the
// file-length target; being a child also lets them see the private route builders.

// The router is the entire public surface of the database service, so these drive it over the
// InMemoryBackend fake instead of mocking the trait: status codes are what the server and
// clients actually depend on. No route here reads state back, so each write is verified
// through the backend's test-only read-backs (`get_state`, `get_clients_by_operation`).
use super::*;
use crate::backends::InMemoryBackend;
use shared::models::operation::Operation;
use axum::body::{Body, to_bytes};
use axum::http::Request;
use tower::ServiceExt;

fn backend() -> Arc<dyn DatabaseBackend> {
    Arc::new(InMemoryBackend::new())
}

/// `oneshot` consumes the router, so every request gets a fresh one over the same backend.
fn app(backend: &Arc<dyn DatabaseBackend>) -> Router {
    create_router(backend.clone())
}

async fn send(router: Router, method: &str, uri: &str, body: Body) -> (StatusCode, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(body);
    let response = router.oneshot(request.unwrap()).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 65536).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

async fn get(router: Router, uri: &str) -> (StatusCode, String) {
    send(router, "GET", uri, Body::empty()).await
}

async fn put(router: Router, uri: &str, body: &str) -> StatusCode {
    let sent = send(router, "PUT", uri, Body::from(body.to_string()));
    sent.await.0
}

async fn register(db: &Arc<dyn DatabaseBackend>, client_id: &str) -> StatusCode {
    let body = format!("{{\"client_id\":\"{}\"}}", client_id);
    let sent = send(app(db), "POST", "/clients", Body::from(body));
    sent.await.0
}

fn sealer() -> DeviceCapabilities {
    DeviceCapabilities::new("sealer".to_string(), vec![Operation::Seal])
}

#[tokio::test]
async fn health_reports_the_backend_it_was_handed() {
    let (status, body) = get(app(&backend()), "/health").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "\"OK\"");
}

async fn state_of(db: &Arc<dyn DatabaseBackend>, client_id: &str) -> Option<ClientState> {
    db.get_state(client_id).await.unwrap()
}

#[tokio::test]
async fn a_registered_client_starts_available_and_can_be_promoted() {
    let db = backend();
    assert_eq!(register(&db, "c1").await, StatusCode::CREATED);
    assert_eq!(state_of(&db, "c1").await, Some(ClientState::AVAILABLE));
    let body = "{\"state\":\"PROCESSING\"}";
    assert_eq!(
        put(app(&db), "/clients/c1/state", body).await,
        StatusCode::OK
    );
    assert_eq!(state_of(&db, "c1").await, Some(ClientState::PROCESSING));
}

#[tokio::test]
async fn each_registered_client_keeps_its_own_state() {
    let db = backend();
    register(&db, "idle").await;
    register(&db, "busy").await;
    put(
        app(&db),
        "/clients/busy/state",
        "{\"state\":\"PROCESSING\"}",
    )
    .await;
    assert_eq!(state_of(&db, "idle").await, Some(ClientState::AVAILABLE));
    assert_eq!(state_of(&db, "busy").await, Some(ClientState::PROCESSING));
}

/// The third state has to be writable over the API, not merely representable in the enum
/// (S-156): the server writes RECEIVING at hand-off, before the device says it started.
#[tokio::test]
async fn a_device_between_hand_off_and_execution_reads_as_receiving() {
    let db = backend();
    register(&db, "holding").await;
    let written = put(app(&db), "/clients/holding/state", "{\"state\":\"RECEIVING\"}").await;
    assert_eq!(written, StatusCode::OK);
    assert_eq!(state_of(&db, "holding").await, Some(ClientState::RECEIVING));
}

#[tokio::test]
async fn capabilities_are_stored_by_the_route_the_device_puts_to() {
    let db = backend();
    let body = serde_json::to_string(&sealer()).unwrap();
    let stored = put(app(&db), "/clients/c1/capabilities", &body).await;
    assert_eq!(stored, StatusCode::OK);
    let sealers = db.get_clients_by_operation(Operation::Seal).await.unwrap();
    assert_eq!(sealers, ["c1"]);
}

/// The routes nothing in the fleet called were deleted, and must stay gone.
#[tokio::test]
async fn the_deleted_read_routes_are_not_served() {
    for uri in ["/clients/c1/state", "/clients/states", "/clients/by-operation/seal"] {
        let status = get(app(&backend()), uri).await.0;
        assert!(status == StatusCode::NOT_FOUND || status == StatusCode::METHOD_NOT_ALLOWED, "{uri}: {status}");
    }
    let removed = send(app(&backend()), "DELETE", "/clients/c1", Body::empty()).await.0;
    assert_eq!(removed, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn create_router_merges_both_groups_neither_of_which_covers_the_other() {
    let client_only = client_routes().with_state(backend());
    let capability_only = capability_routes().with_state(backend());
    let body = serde_json::to_string(&sealer()).unwrap();
    let capabilities = "/clients/c1/capabilities";
    assert_eq!(put(client_only, capabilities, &body).await, StatusCode::NOT_FOUND);
    assert_eq!(
        get(capability_only, "/health").await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(put(app(&backend()), capabilities, &body).await, StatusCode::OK);
    assert_eq!(get(app(&backend()), "/health").await.0, StatusCode::OK);
}

#[tokio::test]
async fn the_collection_route_only_answers_post() {
    let (status, _) = get(app(&backend()), "/clients").await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
}
