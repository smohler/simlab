//! S-155: what a device says about itself between tasks.
//!
//! It has to run BESIDE the session, not inside it. `HttpsClientCommunication::receive` polls
//! in its own internal loop and only returns once a task arrives, so `Session::tick` runs once
//! per task — an idle device never reaches it. A heartbeat written there would report only
//! while there was work, which is the one time nobody needs to ask.
//!
//! Two outputs, because they answer to different readers. The PUT goes out unconditionally, so
//! `reported_ms` advances for as long as the PROCESS lives; the file is touched only when the
//! poll loop is actually turning, which is what lets the container's own healthcheck fail on a
//! wedged loop. Neither alone tells a stuck device from a stopped one.
//!
//! OR when the session is [`Busy`]: a device executing a task, or out of service after a
//! failure, is sleeping outside `receive`, so its poll clock stops for exactly as long as the
//! work takes. The file is the pod's readiness AND liveness probe, and on Kubernetes a failed
//! liveness restarts the container, killing every device in the pod mid-task. A 45-minute step
//! at `--time-factor 1000` is 45 s of sleep; without this it was killed at about 25 s.

use crate::connect::BoxError;
use shared::ClientCommunication;
use shared::liveness::{PollStatus, REPORT_INTERVAL_MS, Report, now_ms};
use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::time::sleep;
use tracing::debug;

/// Where the container's own healthcheck looks in SINGLE mode. `/tmp` because nothing else in
/// the image is reliably writable. A pooled device writes `<this>-<id>` (`pool::Device`).
pub const HEARTBEAT_PATH: &str = "/tmp/heartbeat";

fn database_url() -> String {
    std::env::var("DATABASE_URL").unwrap_or_else(|_| "http://database:9090".to_string())
}

/// Whether this device's session is mid-task. Shared between the session, which holds it, and
/// the reporter beside it, which reads it.
#[derive(Clone, Default)]
pub(crate) struct Busy(Arc<AtomicBool>);

impl Busy {
    /// Busy until the returned guard drops, on every path out of the task.
    pub(crate) fn hold(&self) -> Held {
        self.0.store(true, Ordering::Relaxed);
        Held(self.clone())
    }

    fn is_held(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

pub(crate) struct Held(Busy);

impl Drop for Held {
    fn drop(&mut self) {
        (self.0).0.store(false, Ordering::Relaxed);
    }
}

/// Where one device's reports go: the state service, and a file the container can check itself.
struct Reporter {
    http: reqwest::Client,
    url: String,
    path: PathBuf,
}

impl Reporter {
    fn new(client_id: &str, path: &Path) -> Self {
        Self {
            http: reqwest::Client::new(),
            url: format!("{}/clients/{}/heartbeat", database_url(), client_id),
            path: path.to_path_buf(),
        }
    }

    /// A failed PUT is logged and dropped, never retried and never fatal. A reader already
    /// treats silence as a verdict (`Liveness::Silent`), so a device that ended its session
    /// over an unreachable state service would turn a reporting problem into a real outage.
    async fn report(&self, poll: Option<PollStatus>, busy: bool) {
        if busy || fresh(poll) {
            self.touch();
        }
        if let Err(e) = self.http.put(&self.url).json(&Report { poll }).send().await {
            debug!(url = %self.url, error = %e, "heartbeat PUT failed");
        }
    }

    /// Rewritten rather than `utime`d: the healthcheck reads the mtime, which a write updates.
    /// Failure is silent on purpose — an unwritable `/tmp` would otherwise take a working
    /// device down over its own health report.
    fn touch(&self) {
        let _ = std::fs::write(&self.path, b"1");
    }
}

/// A transport that does not poll has no loop to be stuck in, so it is fresh by default — the
/// same asymmetry `Heartbeat::verdict` applies to `poll: None`.
fn fresh(poll: Option<PollStatus>) -> bool {
    poll.is_none_or(|p| p.fresh_at(now_ms()))
}

/// Never returns: `Infallible` rather than `()` so the caller's `select!` arm is unreachable
/// by the type, not by a panic.
async fn report_forever<T: ClientCommunication>(
    transport: &T,
    client_id: &str,
    path: &Path,
    busy: &Busy,
) -> Infallible {
    let reporter = Reporter::new(client_id, path);
    loop {
        reporter.report(transport.poll_status(), busy.is_held()).await;
        sleep(Duration::from_millis(REPORT_INTERVAL_MS)).await;
    }
}

/// Run `session` with a reporter beside it. Ends exactly when the session does, because the
/// reporter cannot end — `match never {}` needs no panic arm.
pub(crate) async fn beside<T: ClientCommunication>(
    transport: &T,
    client_id: &str,
    path: &Path,
    busy: &Busy,
    session: impl Future<Output = Result<(), BoxError>>,
) -> Result<(), BoxError> {
    tokio::select! {
        result = session => result,
        never = report_forever(transport, client_id, path, busy) => match never {},
    }
}

#[cfg(test)]
#[path = "heartbeat_test.rs"]
mod heartbeat_test;
