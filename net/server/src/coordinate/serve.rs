//! Route wiring and listener startup, moved out of `server/src/main.rs`. One router on one
//! listener: the separate HTTPS router it used to merge in served `/clients/:id/register`,
//! `/clients/:id/tasks/next` and `/tasks/:id/result`, which no device ever called, and was
//! deleted with them. The bind still `expect`s (a bind failure panics the process) and the
//! serve future stays inside `tokio::spawn`.

use super::boot::Boot;
use super::parts::Parts;
use crate::api;
use crate::logging::SERVICE;
use axum::Router;
use tower_http::LatencyUnit;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

pub async fn start(boot: &Boot, parts: &Parts) {
    let app = traced(api::create_router(app_state(parts)));
    let addr = &boot.config.https_addr;
    tracing::info!(service = SERVICE, addr = %addr,
        "[{}] Starting task queue API: {}", SERVICE, addr);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind HTTP server");
    tokio::spawn(async move {
        axum::serve(listener, app)
            .await
            .expect("HTTP server failed");
    });
}

fn app_state(parts: &Parts) -> api::AppState {
    api::AppState {
        task_handler: parts.task_handler.clone(),
        task_queue: parts.task_queue.clone(),
    }
}

/// INFO, not tower_http's DEBUG default (S-154). The FLEET filters it back out —
/// `RUST_LOG=info,tower_http=warn` in the fleet manifest — because these two lines per
/// request were 90.5% of a run's archive (S-176). The capability stays; the default moved.
fn traced(app: Router) -> Router {
    app.layer(
        TraceLayer::new_for_http()
            .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
            .on_response(
                DefaultOnResponse::new()
                    .level(Level::INFO)
                    .latency_unit(LatencyUnit::Millis),
            ),
    )
}
