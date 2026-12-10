use nu_ansi_term::Color;
use tracing_subscriber::{EnvFilter, fmt, fmt::format::FmtSpan};

// Visual icons for different log types
pub const SEND_TO_CLIENT: &str = "➡️"; // Server sending to client
pub const RECV_FROM_CLIENT: &str = "⬅️"; // Server receiving from client
pub const SEND_FROM_CLIENT: &str = "📤"; // Client sending to server
pub const RECV_BY_CLIENT: &str = "📥"; // Client receiving from server
pub const FREEZE: &str = "❄️"; // Client frozen/hung
pub const RECOVER: &str = "♻️"; // Recovered from freeze
pub const DISCONNECT: &str = "⚡"; // Network disconnect
pub const RECONNECT: &str = "🔌"; // Reconnecting
pub const PROCESSING: &str = "⚙️"; // Processing message
pub const BLOCKED: &str = "🚫"; // Blocked by orchestrator
pub const ALLOWED: &str = "✅"; // Allowed by orchestrator
pub const REGISTER: &str = "📝"; // Client registration
pub const STATE_DB: &str = "💾"; // State database update

/// Service color mapping
pub fn service_color(service: &str) -> Color {
    match service {
        "ORCHESTRATOR" => Color::Magenta,
        "SERVER" => Color::Green,
        "CLIENT" => Color::Yellow,
        "DATABASE" => Color::Blue,
        "USER" => Color::LightMagenta,
        "COMPILER" => Color::Cyan,
        _ => Color::White,
    }
}

/// Create a colored service tag for log messages
pub fn colored_service_tag(service: &str) -> String {
    let color = service_color(service);
    format!("{}", color.paint(format!("[{}]", service)))
}

/// Macro for service-tagged logging with colors
#[macro_export]
macro_rules! service_info {
    ($service:expr, $($arg:tt)*) => {
        tracing::info!(
            service = $service,
            "{} {}",
            $crate::utils::logging::colored_service_tag($service),
            format!($($arg)*)
        );
    };
}

#[macro_export]
macro_rules! service_debug {
    ($service:expr, $($arg:tt)*) => {
        tracing::debug!(
            service = $service,
            "{} {}",
            $crate::utils::logging::colored_service_tag($service),
            format!($($arg)*)
        );
    };
}

#[macro_export]
macro_rules! service_warn {
    ($service:expr, $($arg:tt)*) => {
        tracing::warn!(
            service = $service,
            "{} {}",
            $crate::utils::logging::colored_service_tag($service),
            format!($($arg)*)
        );
    };
}

#[macro_export]
macro_rules! service_error {
    ($service:expr, $($arg:tt)*) => {
        tracing::error!(
            service = $service,
            "{} {}",
            $crate::utils::logging::colored_service_tag($service),
            format!($($arg)*)
        );
    };
}

/// Initialize structured logging with service identification
///
/// Sets up:
/// - Color-coded service tags based on service field
/// - Appropriate log levels from RUST_LOG env var
/// - Structured field output
/// - Span lifecycle tracking for request tracing
pub fn init_logging(service: &str) {
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    // Get service color for the startup message
    let color = service_color(service);
    let service_tag = format!("{}", color.paint(format!("[{}]", service)));

    fmt()
        .with_env_filter(env_filter)
        .with_target(false)
        .with_thread_ids(false)
        .with_thread_names(false)
        .with_file(false)
        .with_line_number(false)
        .with_level(true)
        .with_span_events(FmtSpan::CLOSE)
        .compact()
        .init();

    println!("{} Logging initialized", service_tag);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orchestrator() {
        assert_eq!(service_color("ORCHESTRATOR"), Color::Magenta);
    }

    #[test]
    fn server() {
        assert_eq!(service_color("SERVER"), Color::Green);
    }

    #[test]
    fn client() {
        assert_eq!(service_color("CLIENT"), Color::Yellow);
    }

    #[test]
    fn database() {
        assert_eq!(service_color("DATABASE"), Color::Blue);
    }

    #[test]
    fn user() {
        assert_eq!(service_color("USER"), Color::LightMagenta);
    }

    #[test]
    fn compiler() {
        assert_eq!(service_color("COMPILER"), Color::Cyan);
    }

    #[test]
    fn unknown() {
        assert_eq!(service_color("UNKNOWN"), Color::White);
        assert_eq!(service_color(""), Color::White);
    }
}
