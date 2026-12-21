//! The cloud arm against a stub queue: rows when the fleet answers, an error
//! instead of rows when it does not.
//!
//! Its own stub rather than `transport::stub`'s, which is private to that module
//! and answers a fixed number of replies — a whole engine run makes one request per
//! visit, so this one answers forever.

use super::*;
use std::io::{Read, Write};
use std::net::TcpListener;

/// Every poll settles immediately, so a run costs no poll interval. The stamps are
/// the same for every task on purpose: what is under test is that a row exists per
/// experiment, not what the row says.
const DONE: &str = r#"{"task_id":"t","workflow_id":"w","status":"completed","error":null,
    "started_at":"2026-01-01T00:00:00.130Z","completed_at":"2026-01-01T00:00:00.160Z"}"#;

/// A queue that answers every request the same way, forever. Its thread parks in
/// `accept` when the test lets go — the run under test is over by then.
fn always(reply: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    std::thread::spawn(move || {
        while let Ok((mut sock, _)) = listener.accept() {
            let mut buf = [0u8; 4096];
            let _ = sock.read(&mut buf);
            let _ = sock.write_all(reply.as_bytes());
        }
    });
    url
}

fn json(body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// Three experiments over 20 simulated minutes: a whole run, small enough that
/// `Real` at one millisecond per simulated minute sleeps under a frame.
fn tiny() -> Parameters {
    Parameters {
        bpa_num: 2,
        ipb_num: 4,
        total_experiments: 3,
        sim_duration: Some(20.0),
        fail_rate: 0.0,
        ..Default::default()
    }
}

#[test]
fn a_cloud_run_reports_one_row_per_experiment() {
    let params = tiny();
    let events = crate::demand::generate(&params, 7);
    let spec = crate::fidelity::spec(&params, 7, 1.0, 0).unwrap();

    let run = run(&params, &events, &spec, always(json(DONE))).expect("the stub completes");

    assert_eq!(run.results.total, events.len(), "the run lost experiments");
    assert_eq!(
        run.results.experiments.len(),
        params.total_experiments,
        "the engine really ran, so every experiment has a row"
    );
}

/// S-146: the provenance travels with the metrics on EVERY cloud run, not just a bad one —
/// `None` here would mean the summary has nothing to say on the run where it matters.
///
/// A healthy run is the only cheap place to pin that the field is wired to the transport,
/// because a wholly silent one costs `DEFAULT_PATIENCE` (30 s) per attempt and eight
/// attempts per operation; the counting itself is pinned in `cloudporttests.rs`.
#[test]
fn a_cloud_run_carries_the_transports_own_count_of_unanswered_operations() {
    let params = tiny();
    let events = crate::demand::generate(&params, 7);
    let spec = crate::fidelity::spec(&params, 7, 1.0, 0).unwrap();

    let run = run(&params, &events, &spec, always(json(DONE))).expect("the stub completes");

    let silence = run.silence.expect("a cloud run always knows this");
    assert_eq!(silence.timed_out, 0, "a fleet that answered everything was called silent");
    assert!(silence.submitted > 0, "not one operation reached the wire");
    assert_eq!(silence.note(), None, "a healthy run printed a caveat about itself");
}

/// The claim S-41c exists to make: a fleet that refuses ends the run. An empty but
/// successful `Results` would report a facility that processed nothing as if it had.
#[test]
fn a_refusing_queue_ends_the_run_instead_of_reporting_it() {
    let params = tiny();
    let events = crate::demand::generate(&params, 7);
    let spec = crate::fidelity::spec(&params, 7, 1.0, 0).unwrap();
    let refuses = always("HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n".to_string());

    let why = run(&params, &events, &spec, refuses).expect_err("a refused fleet is an error");

    assert!(why.contains("503"), "{why}");
}

/// A device that says it failed. Not a wire error (S-62): `Settled::Refused`, which the
/// walk answers with downtime and a reroute exactly as it answers a drawn failure.
const REFUSED: &str = r#"{"task_id":"t","workflow_id":"w","status":"failed",
    "error":"the device refused","started_at":null,"completed_at":null}"#;

/// S-43: the failure rows are the WALK's, whichever transport produced them, so a cloud
/// run reports rerouting instead of a suspiciously perfect facility.
///
/// The refusal has to come from the FLEET, and that is the whole correction here (S-117).
/// This test used to set `fail_rate: 0.2` and expect rows off an always-completing stub,
/// which was the S-43 contract: the host drew, under cloud as under local. S-55..S-62
/// moved the draw to the device — `Cloud::fails` now always answers false and a container
/// reports its own failure — so the assertion had been failing ever since, unseen because
/// no recipe built the `cloud` feature. `fail_rate` stays 0 to say so: every row below is
/// the fleet's own report.
#[test]
fn a_cloud_run_reports_the_failures_the_walk_recorded() {
    let params = tiny();
    let events = crate::demand::generate(&params, 7);
    let spec = crate::fidelity::spec(&params, 7, 1.0, 0).unwrap();
    let nodes = Graph::build(&params).nodes.len();

    let run = run(&params, &events, &spec, always(json(REFUSED))).expect("a refusal is no error");

    assert!(!run.results.failures.is_empty(), "a refusing fleet reported no failure");
    for f in &run.results.failures {
        assert!(f.node < nodes, "failure at node {} of {nodes}", f.node);
    }
}

/// The other half of the same contract, and the direction that rotted: under cloud the
/// HOST does not draw. `fail_rate` reaches the fleet as each container's `FAIL_RATE`
/// (S-55), so a fleet that completes everything has no failures to report no matter what
/// the host was asked for. Deciding here as well would fail one facility from two
/// generators.
#[test]
fn a_host_fail_rate_draws_nothing_under_cloud() {
    let params = Parameters { fail_rate: 0.2, ..tiny() };
    let events = crate::demand::generate(&params, 7);
    let spec = crate::fidelity::spec(&params, 7, 1.0, 0).unwrap();

    let run = run(&params, &events, &spec, always(json(DONE))).expect("the stub completes");

    assert!(run.results.failures.is_empty(), "the host drew a failure the fleet never had");
}

/// S-44: the utilization series too. Note the task's own check line says "the
/// timeline row count equals total visits" — the timeline is not per-visit, it is
/// one sample per hour of the run, the last ending exactly on
/// `sim_span` (`runner/timeline.rs`), so that is what is asserted.
#[test]
fn a_cloud_run_reports_the_utilization_series() {
    let params = tiny();
    let events = crate::demand::generate(&params, 7);
    let spec = crate::fidelity::spec(&params, 7, 1.0, 0).unwrap();

    let run = run(&params, &events, &spec, always(json(DONE))).expect("the stub completes");

    assert_eq!(run.results.timeline.len(), (run.results.sim_span / 60.0).ceil() as usize, "the sampled series is missing");
    let last = run.results.timeline.last().expect("a last sample");
    assert!((last.t - run.results.sim_span).abs() < 1e-9, "{} vs {}", last.t, run.results.sim_span);
}

/// What a real fleet answers, copied from `curl 127.0.0.1:8000/health` against one: the two
/// fields `net/server/src/api/routes/tasks.rs::health_check` builds, ALPHABETICAL rather than
/// in source order, because `serde_json::json!` without `preserve_order` is a `BTreeMap`.
/// Pinned as a literal because neither crate can import the other (the boundary S-34 exists
/// to keep) — which is also why the probe matches on the field and not on the whole body.
const FLEET_HEALTH: &str = r#"{"service":"server","status":"healthy"}"#;

/// S-129: a fleet is discovered by what it SAYS, not by the fact that something answered.
/// :8000 is a popular port — another repo (`lhandle`) holds it on this machine — and a bare
/// 200 taken as a fleet would dispatch a whole run's operations to a stranger and report the
/// results as a facility's.
#[test]
fn only_a_server_that_names_itself_a_fleet_is_addressed() {
    let fleet = always(json(FLEET_HEALTH));
    assert_eq!(listening(&fleet).as_deref(), Some(fleet.as_str()), "a real fleet");
    let stranger = always(json(r#"{"status":"healthy","service":"lhandle"}"#));
    assert_eq!(listening(&stranger), None, "something else on the port is not a fleet");
}

/// And nothing listening is `None`, not a hang: this probe runs before every `cloud` run
/// that named no queue, so the common answer has to be the cheap one.
#[test]
fn an_empty_port_is_no_fleet() {
    let free = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", free.local_addr().expect("addr"));
    drop(free);
    assert_eq!(listening(&url), None, "nothing is listening at {url}");
}

/// S-104a: the run's own identity names its policy, so every task id and every stamp row
/// in Postgres says which policy produced it — two runs differing only in `--scheduler`
/// used to share a workflow id, which is the one comparison E6 exists to make.
#[test]
fn the_workflow_id_names_the_policy_as_well_as_the_seed() {
    let params = Parameters { scheduler_type: "edf".to_string(), ..tiny() };
    let spec = crate::fidelity::spec(&params, 11, 1.0, 0).unwrap();
    assert_eq!(super::super::workflow(&spec), "simtile-edf-11");
    let other = crate::fidelity::spec(&Parameters { scheduler_type: "hrrn".into(), ..tiny() }, 11, 1.0, 0).unwrap();
    assert_ne!(super::super::workflow(&spec), super::super::workflow(&other), "one seed, two policies, two workflows");
}

/// And the cloud arm ranks with THAT policy, not with a silent fallback: an unknown name
/// ends the run rather than mislabelling it.
#[test]
fn a_cloud_run_refuses_an_unknown_policy_instead_of_ranking_greedily() {
    let params = Parameters { scheduler_type: "edff".to_string(), ..tiny() };
    let events = crate::demand::generate(&params, 7);
    let spec = crate::fidelity::spec(&params, 7, 1.0, 0).unwrap();
    let why = run(&params, &events, &spec, always(json(DONE))).expect_err("'edff' is not a policy");
    assert!(why.contains("edff"), "{why}");
}
