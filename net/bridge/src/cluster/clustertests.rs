//! The cluster's pure decisions: pod readiness, the device census, the relay's target,
//! the AWS describe parsers, the log parser and the id check. Every command around them
//! needs docker or Floci; these need neither.

use super::archive::{log_lines, valid_workflow};
use super::aws::{cluster_status, db_state, postgres_url};
use super::census::census;
use super::kubectl::{pending, ready_ordinals};
use super::lifecycle::wait_with;
use super::manifest::DeviceSpec;
use super::{DEFAULT_PER_POD, absent_ok, per_pod_from, relay, until_every};
use serde_json::{Value, json};
use std::time::Duration;

fn pod(name: &str, ready: bool) -> Value {
    let status = if ready { "True" } else { "False" };
    json!({"metadata": {"name": name}, "status": {"phase": "Running",
        "conditions": [{"type": "Ready", "status": status}],
        "containerStatuses": [{"name": "client", "restartCount": 0, "state": {"running": {}}}]}})
}

fn waiting(name: &str, reason: &str, restarts: u32, init: bool) -> Value {
    let key = if init { "initContainerStatuses" } else { "containerStatuses" };
    let mut p = pod(name, false);
    p["status"][key] = json!([{"name": "c", "restartCount": restarts, "state": {"waiting": {"reason": reason}}}]);
    p
}

fn list(pods: Vec<Value>) -> String {
    json!({"kind": "List", "items": pods}).to_string()
}

#[test]
fn pending_is_empty_when_every_expected_pod_is_ready() {
    let pods = list(vec![pod("database-1", true), pod("server-1", true), pod("devices-0", true)]);
    assert_eq!(pending(&pods, 3), Ok(Vec::new()));
}

#[test]
fn pending_ignores_a_terminating_pod() {
    let mut old = pod("devices-0", false);
    old["metadata"]["deletionTimestamp"] = json!("2026-11-26T10:00:00Z");
    assert_eq!(pending(&list(vec![pod("devices-0", true), old]), 1), Ok(Vec::new()));
}

#[test]
fn pending_names_the_pod_that_never_will_be_ready() {
    let never = list(vec![pod("server-1", true), waiting("devices-1", "ErrImageNeverPull", 0, false)]);
    let why = pending(&never, 2).expect_err("an image that was not imported");
    assert!(why.contains("devices-1") && why.contains("ErrImageNeverPull"), "{why}");
    let init = list(vec![waiting("devices-0", "CreateContainerConfigError", 0, true)]);
    assert!(pending(&init, 1).is_err(), "init containers count too");
}

#[test]
fn pending_fails_a_crash_loop_from_the_second_restart_only() {
    let once = list(vec![waiting("devices-0", "CrashLoopBackOff", 1, false)]);
    assert_eq!(pending(&once, 1), Ok(vec!["devices-0".to_string()]), "one restart is the startup race");
    let twice = list(vec![waiting("devices-0", "CrashLoopBackOff", 2, false)]);
    assert!(pending(&twice, 1).expect_err("the binary itself").contains("CrashLoopBackOff"));
    let failed = json!({"metadata": {"name": "devices-0"}, "status": {"phase": "Failed"}});
    assert!(pending(&list(vec![failed]), 1).is_err());
}

#[test]
fn pending_reports_pods_not_yet_scheduled() {
    let left = pending(&list(vec![pod("database-1", true)]), 4).expect("not failed");
    assert_eq!(left, ["(1 of 4 pods reported)"]);
    assert!(pending("not json", 1).is_err());
}

#[test]
fn ready_ordinals_are_the_ready_device_pods_only() {
    let pods = list(vec![pod("devices-2", true), pod("devices-0", false), pod("server-1", true),
        pod("devices-1", true), pod("devices-x", true)]);
    assert_eq!(ready_ordinals(&pods), Ok(vec![1, 2]));
}

#[test]
fn census_counts_the_devices_of_ready_pods_in_device_order() {
    let devices: Vec<DeviceSpec> = (1..=10).map(|i| DeviceSpec {
        id: format!("sim-device-{i}"), device_type: "storage".into(), operations: vec!["wait".into()], seed: i,
    }).collect();
    let rows = census(&devices, 5, &[1]);
    let ids: Vec<&str> = rows.iter().map(|r| r.device.as_str()).collect();
    assert_eq!(ids, ["sim-device-6", "sim-device-7", "sim-device-8", "sim-device-9", "sim-device-10"]);
    assert!(census(&devices, 5, &[]).is_empty());
}

#[test]
fn the_device_configmap_parses_back_into_devices_and_k() {
    let devices = r#"[{"id":"sim-device-1","device_type":"storage","operations":["wait"],"seed":1,"extra":true}]"#;
    let map = json!({"data": {"devices.json": devices, "devices-per-pod": "3"}}).to_string();
    let (parsed, k) = super::census::config(&map).expect("parses, unknown fields ignored");
    assert_eq!((parsed.len(), k), (1, 3));
    assert!(super::census::config("{}").is_err());
}

#[test]
fn the_relay_prefers_bridge_then_the_first_named_network_with_an_ip() {
    let both = r#"{"zeta":{"IPAddress":"10.1.0.2"},"bridge":{"IPAddress":"172.17.0.3"}}"#;
    assert_eq!(relay::target(both), Ok(("bridge".into(), "172.17.0.3".into())));
    let others = r#"{"bridge":{"IPAddress":""},"b-net":{"IPAddress":"10.2.0.2"},"a-net":{"IPAddress":""}}"#;
    assert_eq!(relay::target(others), Ok(("b-net".into(), "10.2.0.2".into())));
    assert!(relay::target(r#"{"bridge":{"IPAddress":""}}"#).is_err());
}

/// Shapes from the spike's `describe-db-instances` / `describe-cluster` answers.
#[test]
fn the_aws_describe_answers_parse() {
    let creating = r#"{"DBInstances":[{"DBInstanceIdentifier":"simlab-pg","DBInstanceStatus":"creating"}]}"#;
    assert_eq!(db_state(creating), Ok(("creating".into(), None)));
    let up = r#"{"DBInstances":[{"DBInstanceIdentifier":"simlab-pg","DBInstanceStatus":"available",
        "Engine":"postgres","Endpoint":{"Address":"172.17.0.2","Port":7001}}]}"#;
    assert_eq!(db_state(up), Ok(("available".into(), Some(("172.17.0.2".into(), 7001)))));
    assert!(db_state(r#"{"DBInstances":[]}"#).is_err());
    let cluster = r#"{"cluster":{"name":"simlab","status":"ACTIVE","endpoint":"https://localhost:6500","version":"1.29"}}"#;
    assert_eq!(cluster_status(cluster), Ok("ACTIVE".into()));
    assert!(cluster_status("{}").is_err());
}

#[test]
fn the_postgres_url_names_user_password_endpoint_and_database() {
    assert_eq!(postgres_url("172.17.0.2", 7001), "postgres://simlab:simlab-local@172.17.0.2:7001/simlab");
}

#[test]
fn log_lines_parse_strip_ansi_drop_unstamped_and_sort_by_stamp() {
    let text = "[pod/devices-0/client] 2026-11-26T10:00:00.2Z \u{1b}[33m[CLIENT]\u{1b}[0m second\n\
        not a log line\n\
        [pod/devices-0/client] no stamp here\n\
        [pod/server-1/queue] 2026-11-26T10:00:00.1Z first | with a pipe\n";
    let rows = log_lines(text);
    let got: Vec<(&str, &str, &str)> = rows.iter().map(|r| (r.service.as_str(), r.stamped.as_str(), r.line.as_str())).collect();
    assert_eq!(got, [
        ("server-1/queue", "2026-11-26T10:00:00.1Z", "first | with a pipe"),
        ("devices-0/client", "2026-11-26T10:00:00.2Z", "[CLIENT] second"),
    ]);
}

#[test]
fn the_workflow_id_is_one_safe_path_segment() {
    assert!(valid_workflow("simtile-greedy-42").is_ok());
    assert!(valid_workflow("v1.2_x").is_ok());
    for bad in ["a/b", "x;y", "", "..", "a b"] {
        assert!(valid_workflow(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn per_pod_falls_back_to_five_for_missing_zero_or_junk() {
    for text in [None, Some("0"), Some("junk"), Some("-1")] {
        assert_eq!(per_pod_from(text), DEFAULT_PER_POD, "{text:?}");
    }
    assert_eq!(per_pod_from(Some("3")), 3);
    assert_eq!(DEFAULT_PER_POD, 5);
}

/// Every removal takes the container's ANONYMOUS volumes with it. Floci's k3s declares four
/// (one holds the imported image) and RDS postgres one; without `-v` the sweep leaked them
/// under hash names no later `name=floci-aws-` sweep can find, while `--down` said Ok.
#[test]
fn a_container_removal_takes_its_anonymous_volumes() {
    assert_eq!(super::RM, ["rm", "-f", "-v"]);
}

/// `kubectl logs --prefix` glues a container's unterminated last line to the next container's
/// first, and a `/health` body (`"OK"`, `{...}`) has no newline: the e2e archive filed
/// `devices-0/client`'s first line under `wait-deps`. So the init container's curls print nothing.
#[test]
fn the_wait_deps_init_container_prints_nothing_into_the_log_archive() {
    let script = super::manifest::WAIT_DEPS;
    assert_eq!(script.matches("curl ").count(), 2, "{script}");
    assert_eq!(script.matches("curl -sf -o /dev/null ").count(), 2, "{script}");
}

#[test]
fn a_removal_of_something_absent_is_a_success() {
    assert_eq!(absent_ok(Err("Error: No such container: simlab-queue".into())), Ok(()));
    assert_eq!(absent_ok(Err("get simlab-floci-data: no such volume".into())), Ok(()));
    assert!(absent_ok(Err("permission denied".into())).is_err());
    assert_eq!(absent_ok(Ok(String::new())), Ok(()));
}

/// The polling loops, driven by a scripted probe at a 1 ms step.
#[test]
fn until_retries_errors_and_reports_the_last_reason_on_timeout() {
    let mut calls = 0;
    let probe = || { calls += 1; if calls < 3 { Err("refused".to_string()) } else { Ok(true) } };
    assert_eq!(until_every(Duration::from_secs(1), Duration::from_millis(1), "x", probe), Ok(()));
    let never = until_every(Duration::from_millis(5), Duration::from_millis(1), "floci", || Err("refused".into()));
    let why = never.expect_err("times out");
    assert!(why.contains("floci") && why.contains("refused"), "{why}");
    assert!(until_every(Duration::from_millis(5), Duration::from_millis(1), "y", || Ok(false)).is_err());
}

#[test]
fn wait_ready_succeeds_once_pods_are_ready_and_fails_fast_on_a_doomed_pod() {
    let step = Duration::from_millis(1);
    // Popped from the back: first nothing scheduled, then the one pod Ready.
    let mut answers = vec![list(vec![pod("devices-0", true)]), list(vec![])];
    let ok = wait_with(1, Duration::from_secs(1), step, || Ok(answers.pop().unwrap_or_default()));
    assert_eq!(ok, Ok(()));
    let doomed = || Ok(list(vec![waiting("devices-0", "ImagePullBackOff", 0, false)]));
    assert!(wait_with(1, Duration::from_secs(5), step, doomed).expect_err("fast").contains("ImagePullBackOff"));
    let slow = wait_with(2, Duration::from_millis(5), step, || Ok(list(vec![])));
    assert!(slow.expect_err("timeout").contains("(0 of 2 pods reported)"));
    assert!(wait_with(1, Duration::from_secs(1), step, || Err("kubectl died".into())).is_err());
}
