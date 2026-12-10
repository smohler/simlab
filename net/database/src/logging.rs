use axum::Router;
use tower_http::LatencyUnit;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

pub const SERVICE: &str = "DATABASE";

/// Request tracing at INFO — the same promotion `net/server`'s `coordinate::serve::traced`
/// already applies, mirrored here because the two services are read side by side (S-154).
///
/// A bare `TraceLayer::new_for_http()` is tower_http's DEFAULTS, which are DEBUG. So one
/// service logged every request from this layer and the other logged none, from what looked
/// like the same line of code.
///
/// The FLEET now switches this off — the fleet manifest hands both services
/// `RUST_LOG=info,tower_http=warn`, because at a device heartbeat per second these two lines
/// per request were 90.5% of a run's whole archive (S-176). The promotion stays here on
/// purpose: it is what makes the layer available to a `RUST_LOG` that asks for it, and the
/// 200-per-request count is a real diagnostic when a run is being taken apart. It is the
/// DEFAULT that was wrong, not the capability.
pub fn traced(app: Router) -> Router {
    app.layer(
        TraceLayer::new_for_http()
            .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
            .on_response(
                DefaultOnResponse::new().level(Level::INFO).latency_unit(LatencyUnit::Millis),
            ),
    )
}

// Database operations
pub const DB_WRITE: &str = "💾";
pub const DB_QUERY: &str = "🔎";

// Client registry
pub const CLIENT_REGISTERED: &str = "➕";
pub const CLIENT_UPDATED: &str = "🔄";

// Workflow state
pub const STATE_PERSISTED: &str = "💿";

#[cfg(test)]
mod tests {
    // These markers are a grep interface, not decoration: `just analyze-logs` and the
    // documented `grep` recipes select lines by marker alone. A duplicate would silently
    // make one of those greps return another operation's lines, which is the one mistake
    // a copy-paste here can make, so that is what this pins.
    use super::*;

    const MARKERS: [(&str, &str); 5] = [
        ("DB_WRITE", DB_WRITE),
        ("DB_QUERY", DB_QUERY),
        ("CLIENT_REGISTERED", CLIENT_REGISTERED),
        ("CLIENT_UPDATED", CLIENT_UPDATED),
        ("STATE_PERSISTED", STATE_PERSISTED),
    ];

    #[test]
    fn every_marker_is_distinct_so_a_grep_selects_one_operation() {
        let mut seen = std::collections::HashMap::new();
        for (name, marker) in MARKERS {
            let clash = seen.insert(marker, name);
            assert_eq!(clash, None, "{} reuses {:?}", name, marker);
        }
        assert_eq!(seen.len(), MARKERS.len());
    }

    #[test]
    fn the_service_field_matches_the_name_the_log_recipes_filter_on() {
        assert_eq!(SERVICE, "DATABASE");
    }
}
