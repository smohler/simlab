//! Tests for the binary's own routing. Every verb arm past these ends in docker, aws or
//! kubectl, which a unit test cannot see and must not start; what is pinned here are the
//! arms that refuse BEFORE touching any of them.

use super::*;
use std::path::PathBuf;

/// A staged pair the way the host writes it: `demand.json` and `facility.json` in one
/// directory, which is what [`input::parse`]'s positional form assumes.
fn staged_dir(name: &str, experiments: usize) -> input::Args {
    let dir = std::env::temp_dir().join(format!("bridge-main-staged-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("staging dir");
    let rows: Vec<String> = (0..experiments).map(|i| format!("{{\"experiment_id\":{i}}}")).collect();
    let submission = dir.join(input::DEMAND_FILE);
    std::fs::write(&submission, format!("[{}]", rows.join(","))).expect("submission");
    input::Args {
        submission,
        facility: dir.join(input::FACILITY_FILE),
        docker: true,
        ..Default::default()
    }
}

/// Without `--docker` the bridge refuses by name. It used to run simulations; a build
/// that quietly emitted a default `Record` here would be indistinguishable from a real
/// result.
#[test]
fn a_local_run_is_refused_by_name() {
    let args = input::Args { docker: false, ..staged_dir("local", 1) };
    let err = start(&args).expect_err("netbridge no longer runs simulations");
    assert_eq!(err, NO_LOCAL_RUN);
}

/// A missing submission is refused before any bring-up starts. The bridge's whole error
/// contract is that a failure exits non-zero with a reason instead of emitting a record.
#[test]
fn a_missing_submission_is_an_error_not_an_empty_fleet() {
    let mut args = staged_dir("missing", 1);
    args.submission = args.submission.with_file_name("nothing.json");
    let err = staged(&args).expect_err("no submission, no fleet");
    assert!(err.contains("nothing.json"), "{err}");
}

/// `--detach` checks the stage before it touches docker: the args point at nothing, so an
/// arm that built an image or asked the cluster first would fail with a different message.
#[test]
fn a_detach_refuses_a_bad_stage_before_touching_docker() {
    let args = input::Args {
        detach: true,
        submission: PathBuf::from("/nonexistent/demand.json"),
        facility: PathBuf::from("/nonexistent/facility.json"),
        ..Default::default()
    };
    let err = dispatch(&args).expect_err("nothing is staged");
    assert!(err.contains("/nonexistent/demand.json"), "{err}");
}

/// The workflow id comes off the staged facility, and a directory without one names no
/// run — a read from it then asks for `unknown`, never for a real id.
#[test]
fn a_stage_without_a_facility_names_no_run() {
    let args = staged_dir("nofacility", 1);
    assert_eq!(workflow(&args), input::UNKNOWN_WORKFLOW);
}
