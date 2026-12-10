//! Tests for [`super`]. Deliberately NO stub bridge: `SIMLAB_BRIDGE` is process-global and
//! `stubtests.rs` serializes it on a mutex of its own, so a second module reaching for the
//! same variable would race with it under cargo's parallel test threads. What is left — the
//! staged params and the message — is the half that is this module's own.
//!
//! The wire half is S-101b's own check: detach against a live fleet, kill the terminal, and
//! read the report back with the laptop process gone. That `--detach` is not a fifth deploy verb
//! is pinned in `deploytests.rs`, because `Verb::flag` is private to that module.

use super::*;
use crate::parameters::Parameters;

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("simlab-host-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch dir");
    dir
}

/// The container's only input. A params file that did not round-trip is a fleet baked for one
/// facility running a simulation of another, and nothing in either half would say so.
#[test]
fn the_staged_params_are_the_facility_the_container_will_simulate() {
    let dir = scratch("roundtrip");
    let params = Parameters { bpa_num: 3, ipb_num: 7, total_experiments: 11, ..Default::default() };

    stage_params(&dir, &params).expect("staged");

    let text = std::fs::read_to_string(dir.join(PARAMS_FILE)).expect("the file is there");
    let back: Parameters = serde_json::from_str(&text).expect("valid params json");
    assert_eq!((back.bpa_num, back.ipb_num, back.total_experiments), (3, 7, 11));
}

/// Written where the two files [`super::bridge::stage`] already writes are, so the guest is
/// handed one directory and no flags. `-p` on the container's command line reads it by name.
#[test]
fn it_is_staged_beside_the_demand_and_the_facility() {
    let dir = scratch("beside");

    stage_params(&dir, &Parameters::default()).expect("staged");

    assert_eq!(dir.join(PARAMS_FILE).file_name().expect("a name"), "params.json");
    assert!(dir.join(PARAMS_FILE).is_file(), "{}", dir.display());
}

/// Read by people three hours after the run started, so it is indented rather than the one
/// long line [`super::bridge::stage`] writes for machines.
#[test]
fn it_is_readable_rather_than_one_line() {
    let dir = scratch("pretty");

    stage_params(&dir, &Parameters::default()).expect("staged");

    let text = std::fs::read_to_string(dir.join(PARAMS_FILE)).expect("the file");
    assert!(text.lines().count() > 10, "one line is not a record anybody reads: {text}");
}

/// Both ways out, because they answer different questions: the log is live and dies with the
/// cluster, the file is on disk and outlives the fleet. A message naming only one of them
/// leaves the caller without the half they need.
#[test]
fn the_message_names_the_container_the_log_and_the_report() {
    let record = bridge::Record {
        containers_up: 10,
        report: "/repo/target/fleet/host/report.txt".to_string(),
        ..Default::default()
    };

    let line = describe(&record);

    assert!(line.contains("simlab-host"), "{line}");
    assert!(line.contains(FOLLOW), "{line}");
    assert!(line.contains("/repo/target/fleet/host/report.txt"), "{line}");
    assert!(line.contains("10 devices"), "the fleet it addresses: {line}");
}

/// A bridge older than the field reports no path, and the message says so rather than naming
/// a plausible one — a guessed path that holds last week's report is worse than no path.
#[test]
fn an_older_bridge_that_reports_no_path_is_not_given_a_guessed_one() {
    let line = describe(&bridge::Record { containers_up: 4, ..Default::default() });

    assert!(line.contains("no report path"), "{line}");
    assert!(!line.contains("hostrun"), "a path was invented: {line}");
}
