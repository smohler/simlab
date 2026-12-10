//! No fleet needed for any of this: the PUT is pointed at a closed port on purpose, which is
//! also how the "a failed report is not fatal" contract gets exercised.

use super::*;

/// A port nothing listens on. Every `report` here fails its PUT, and none of them may panic.
const NOWHERE: &str = "http://127.0.0.1:1/clients/dev/heartbeat";

fn reporter(tag: &str) -> Reporter {
    let path = std::env::temp_dir().join(format!("s155-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    Reporter {
        http: reqwest::Client::new(),
        url: NOWHERE.to_string(),
        path,
    }
}

fn polled(age_ms: u64, interval_ms: u64) -> Option<PollStatus> {
    Some(PollStatus { last_ms: now_ms() - age_ms, interval_ms })
}

/// The healthcheck's whole job: a wedged loop must NOT leave a fresh file behind, or the
/// container reports itself healthy while doing nothing.
#[tokio::test]
async fn a_stuck_loop_does_not_touch_the_file() {
    let r = reporter("stuck");
    r.report(polled(60_000, 250), false).await;
    assert!(!std::path::Path::new(&r.path).exists(), "a stuck device looked healthy");
}

/// And the other direction, which is the one a naive implementation gets right by accident:
/// a device that just polled does touch it.
#[tokio::test]
async fn a_turning_loop_touches_the_file() {
    let r = reporter("fresh");
    r.report(polled(0, 250), false).await;
    assert!(std::path::Path::new(&r.path).exists(), "a healthy device looked stuck");
    let _ = std::fs::remove_file(&r.path);
}

/// A device mid-task sleeps outside `receive`, so its poll clock is exactly as stale as a
/// wedged one's. It must still touch the file: the file is the pod's liveness probe, and a
/// failed liveness restarts the container and every device in the pod with it.
#[tokio::test]
async fn a_busy_device_touches_the_file_although_its_loop_is_not_turning() {
    let r = reporter("busy");
    r.report(polled(60_000, 250), true).await;
    assert!(std::path::Path::new(&r.path).exists(), "a busy device looked stuck");
    let _ = std::fs::remove_file(&r.path);
}

/// Busy lasts exactly as long as the guard, so an idle device is judged by its poll loop again
/// the moment its task ends — on the error path too, since the guard drops either way.
#[test]
fn busy_is_held_until_the_guard_drops() {
    let busy = Busy::default();
    assert!(!busy.is_held(), "a new session is idle");
    let held = busy.hold();
    assert!(busy.clone().is_held(), "the reporter's clone sees the session's hold");
    drop(held);
    assert!(!busy.is_held());
}

/// The state service being unreachable must not stop the file being written — the two outputs
/// answer to different readers, and a device whose PUT fails is still a working device.
#[tokio::test]
async fn an_unreachable_database_does_not_stop_the_local_signal() {
    let r = reporter("unreachable");
    r.report(polled(0, 250), false).await;
    assert!(std::path::Path::new(&r.path).exists());
    let _ = std::fs::remove_file(&r.path);
}

/// A transport that does not poll is not stuck, so it is fresh — otherwise every non-polling
/// transport would fail its own healthcheck forever.
#[test]
fn no_poll_status_is_fresh_rather_than_stale() {
    assert!(fresh(None));
}

/// Called with `now_ms()` at read time, so the tolerance is `PollStatus::fresh_at`'s and not a
/// second copy of the rule. Pinned at both sides of the boundary it inherits.
#[test]
fn freshness_is_the_shared_rule_not_a_local_one() {
    let quick = 50;
    assert!(fresh(polled(REPORT_INTERVAL_MS + quick, quick)), "the worst healthy case");
    assert!(!fresh(polled(REPORT_INTERVAL_MS + 3 * quick, quick)), "past two intervals");
    assert!(!fresh(Some(PollStatus { last_ms: 0, interval_ms: quick })), "never polled");
}

/// The fleet manifest sets `DATABASE_URL`; the fallback is the service name the fleet uses, so a
/// device with no env still reports somewhere real rather than to localhost.
#[test]
fn the_default_database_is_the_fleets_own_service() {
    let url = database_url();
    assert!(url.starts_with("http://"), "{url}");
    assert!(url.contains(":9090") || std::env::var("DATABASE_URL").is_ok(), "{url}");
}

/// The path is absolute and in `/tmp`: the healthcheck runs with an unspecified working
/// directory, so a relative path would have it stat something else.
#[test]
fn the_healthcheck_path_is_where_the_healthcheck_looks() {
    assert_eq!(HEARTBEAT_PATH, "/tmp/heartbeat");
    assert!(std::path::Path::new(HEARTBEAT_PATH).is_absolute());
}
