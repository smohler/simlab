//! `simulate.rs`'s tests, moved out when the experiment-file route took that file past 250
//! lines. Behavior-preserving: the same tests, dedented one level, plus the file route's own.

use super::*;

fn small() -> parameters::Parameters {
    parameters::Parameters { total_experiments: 20, ..Default::default() }
}

/// The default request is the run the web layer has always got, and it reports no
/// fleet — `local` has none, and an invented count would be the bug S-52 guards.
#[test]
fn a_local_run_carries_the_graph_and_no_fleet() {
    let out = run(&small(), 42, "local").expect("local never fails");
    assert_eq!(out.results.total, 20);
    assert!(out.graph.nodes.len() >= small().bpa_num * small().ipb_num);
    assert!(out.fleet.is_none(), "a local run has no containers to count");
}

fn lab() -> lab_manifest::Manifest {
    lab_manifest::parse(
        "[[bench]]\nname = \"A\"\ninstruments = [{ name = \"H\", capacity = \"storage\" }, \
         { name = \"R\", capacity = \"single\", duration = \"long\", processing_time = 4 }, { name = \"B\", capacity = \"trash\" }]",
    )
    .unwrap()
}

/// The editor's lab replaces the random layout, ratios and all: `ipb_num = 4` against
/// five asked-for types is refused for the random layout (below) and irrelevant here.
#[test]
fn a_declared_lab_runs_on_exactly_its_instruments() {
    let params = parameters::Parameters { bpa_num: 5, ipb_num: 4, class_mix: [1.0, 0.0, 0.0, 0.0], ..small() };
    let out = run_lab(&params, &lab(), 42, "local").expect("a walkable lab runs");
    let names: Vec<_> = out.graph.nodes.iter().map(|n| n.name.clone().unwrap()).collect();
    assert_eq!((names, out.results.total), (["H", "R", "B"].map(String::from).to_vec(), 20));
}

#[test]
fn a_declared_lab_refuses_a_cloud_run() {
    assert!(run_lab(&small(), &lab(), 42, "cloud").unwrap_err().contains("locally"));
}

/// A body carrying `experiments` runs exactly that file: here a saved week, which must run as
/// the generated week it came from — the page's heavy-run route for an imported file.
#[test]
fn an_experiment_file_in_the_body_is_the_demand() {
    let params = parameters::Parameters { samples_min: 2, samples_max: 3, steps_min: 3, steps_max: 5, ..small() };
    let events = demand::generate(&params, 42);
    let text = crate::protocol::export::to_text(&crate::protocol::export::week(&events, (&crate::graph::Graph::build(&params), &params), 42).unwrap());
    let body = format!(r#"{{"params": {}, "experiments": {text}}}"#, serde_json::to_string(&params).unwrap());
    let req: SimRequest = serde_json::from_str(&body).expect("the page's body parses");
    let out = dispatch(&req).expect("a saved week runs");
    let generated = run(&params, 42, "local").expect("the week it came from");
    assert_eq!(serde_json::to_value(&out.results).unwrap(), serde_json::to_value(&generated.results).unwrap());
}

/// A bad file is refused with `protocol`'s own words, on the lab path and off it.
#[test]
fn a_bad_experiment_file_is_refused_with_its_reason() {
    let slow = r#"{"experiments":[{"samples":1,"steps":[{"kind":"Multi/Long","samples":[0],"deps":[]}]}]}"#;
    assert!(run_file(&small(), slow, Some(&lab()), 42, "local").unwrap_err().contains("Multi/Long"));
    assert!(run_file(&small(), slow, Some(&lab()), 42, "cloud").unwrap_err().contains("locally"));
    assert!(run_file(&small(), r#"{"experiments":[]}"#, None, 42, "local").unwrap_err().contains("no experiments"));
}

/// A typo must not silently become a local run: the whole point of the fidelity
/// axis is that a distributed finding is attributable.
#[test]
fn an_unknown_fidelity_is_refused_by_name() {
    let e = run(&small(), 42, "dokcer").expect_err("'dokcer' must not resolve");
    assert!(e.contains("dokcer"), "{e}");
}

/// S-166: the page's own 5x4 boot config. The CLI refuses it from a file; this route
/// answered 200 and built a 20-node lab holding 4 of the 5 types, with no Trash at all.
#[test]
fn a_facility_no_bench_can_hold_is_refused_rather_than_quietly_built() {
    let params = parameters::Parameters { bpa_num: 5, ipb_num: 4, ..small() };
    let e = run(&params, 42, "local").expect_err("4 slots cannot hold 5 types");
    assert!(e.contains("ipb_num = 4"), "the error must name the parameter to raise: {e}");
    assert!(e.contains('5'), "and the number of types it must reach: {e}");
}

/// A queue that answers every request as one completed task, forever. Its own
/// rather than `fidelity::queue`'s, which is private to that module.
#[cfg(feature = "cloud")]
fn stub_queue() -> String {
    use std::io::{Read, Write};
    const DONE: &str = r#"{"task_id":"t","workflow_id":"w","status":"completed","error":null,
        "started_at":"2026-01-01T00:00:00.130Z","completed_at":"2026-01-01T00:00:00.160Z"}"#;
    let reply = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{DONE}",
        DONE.len()
    );
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    std::thread::spawn(move || {
        while let Ok((mut sock, _)) = listener.accept() {
            let _ = sock.read(&mut [0u8; 4096]);
            let _ = sock.write_all(reply.as_bytes());
        }
    });
    url
}

/// S-46, behavior 2 through the web route's own function: a `cloud` run answers with
/// the graph AND the per-dot stamps the tracker and the animation read. A response
/// carrying metrics but no dot timeline is what made the browser print "per-dot
/// timeline: memory only", and that copy is gone (S-45) because this is now true.
#[cfg(feature = "cloud")]
#[test]
fn a_cloud_run_answers_with_a_graph_and_per_dot_stamps_to_animate() {
    // `ipb_num` is 5 because S-118 refuses a bench with fewer slots than the ratios ask
    // for types, and the default ratios ask for all 5. It was 4, which made this test red
    // from S-118 until S-182 without failing anything the gate ran.
    let p = parameters::Parameters {
        bpa_num: 2, ipb_num: 5, total_experiments: 3, sim_duration: Some(20.0),
        fail_rate: 0.0, ..Default::default()
    };
    // Held across the whole run (S-182): `QUEUE_ENV` is process-global, and a cloud test
    // elsewhere in this binary asserts what happens when NOTHING is deployed. Leaking this
    // var into it made that test adopt this stub and pass its failing bring-up.
    let _fleet = crate::fidelity::FLEET_ENV.lock().unwrap_or_else(|e| e.into_inner());
    unsafe { std::env::set_var(fidelity::QUEUE_ENV, stub_queue()) }
    let out = run(&p, 7, "cloud").expect("the stub queue completes every task");
    unsafe { std::env::remove_var(fidelity::QUEUE_ENV) }

    assert_eq!(out.graph.nodes.len(), 10, "2 benches x 5 instruments to render");
    assert_eq!(out.results.experiments.len(), 3, "one row per experiment to track");
    let dot = &out.results.experiments[0].path.dots[0];
    assert!(!dot.steps.is_empty(), "a dot with no visits cannot animate");
    assert_eq!(dot.arrivals.len(), dot.steps.len(), "one arrival per visit");
    assert_eq!(dot.departures.len(), dot.steps.len(), "one departure per visit");
}

/// rms on a declared lab is refused by name when the week has no recurring task, and runs
/// when it has one: the lab routes share `labweek::scenario`, which makes the check.
#[test]
fn a_declared_lab_refuses_rms_with_no_recurring_task() {
    let rms = parameters::Parameters { scheduler_type: "rms".into(), class_mix: [1.0, 0.0, 0.0, 0.0], ..small() };
    let err = run_lab(&rms, &lab(), 42, "local").map(|_| ()).unwrap_err();
    assert!(err.contains("no periodic tasks"), "{err}");
    let periodic = parameters::Parameters { periodic_experiments: 2, ..rms };
    assert!(run_lab(&periodic, &lab(), 42, "local").is_ok());
}

/// A class the mix weights and the facility lacks is a refusal naming it, on the random layout
/// and on a declared lab, never the routing panic.
#[test]
fn a_weighted_class_the_facility_lacks_is_refused_by_name() {
    let none = parameters::Parameters { node_type_ratios: [0.4, 0.4, 0.0, 0.0, 0.2, 0.0], ..small() };
    let e = run(&none, 42, "local").unwrap_err();
    assert!(e.contains("Multi/Short") && e.contains("weight to 0"), "{e}");
    let e = run_lab(&small(), &lab(), 42, "local").unwrap_err();
    assert!(e.contains("Multi/Short"), "{e}");
}

/// Issue #62: a declared lab skips `Parameters::validate` (its checks are the random layout's),
/// but not the ceilings on the work. Before the fix this ran.
#[test]
fn a_declared_lab_is_under_the_ceilings_too() {
    let params = parameters::Parameters { storage_capacity: parameters::MOST_SLOTS + 1, class_mix: [1.0, 0.0, 0.0, 0.0], ..small() };
    assert!(run_lab(&params, &lab(), 42, "local").unwrap_err().contains("storage_capacity"));
}

/// A rule the server does not have is refused by name on every route, never run as fcfs under
/// its label: a typo, and CP-SAT on a server built without it (the web page's).
#[test]
fn a_rule_the_server_lacks_is_refused_by_name() {
    let mut names = vec!["nosuchrule"];
    if cfg!(not(feature = "cpsat")) {
        names.push("planned:cpsat");
    }
    for name in names {
        let params = parameters::Parameters { scheduler_type: name.into(), class_mix: [1.0, 0.0, 0.0, 0.0], ..small() };
        assert!(run(&params, 42, "local").unwrap_err().contains(&format!("unknown scheduler '{name}'")), "{name}");
        assert!(run_lab(&params, &lab(), 42, "local").is_err(), "{name}");
    }
}

/// A planned day run through the server carries its plan beside what happened (`Results.plan`).
#[test]
fn a_planned_day_reports_its_plan() {
    let params = parameters::Parameters { scheduler_type: "replanned:srtf".into(), ..small() };
    let plan = run(&params, 42, "local").expect("a planned day runs").results.plan.expect("its plan");
    assert_eq!(plan.planner, "srtf");
    assert!(plan.result_time.is_some_and(|t| t > 0.0) && plan.makespan.is_some());
}
