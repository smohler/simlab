//! Tests for [`super`]. Split out of `protocol.rs` (S-82), which was 319 raw lines.
//!
//! Was the `#[path]` sibling `src/protocoltests.rs`; moved here unchanged when `protocol`
//! became a folder for its export, kind table and scenario (`src/` root was at 16 of 16 files).

use super::*;
use super::kinds::CLASSES;

/// One experiment, four samples, a diverging pair that both depend on step 0.
const FORK: &str = r#"{"experiments":[{"samples":4,"steps":[
    {"kind":"Multi/Short","samples":[0,1,2,3],"deps":[]},
    {"kind":"Single/Long","samples":[0,1],"deps":[0]},
    {"kind":"Single/Long","samples":[2,3],"deps":[0]},
    {"kind":"Multi/Short","samples":[0,1,2,3],"deps":[1,2]}]}]}"#;

fn load_ok(text: &str) -> Vec<DemandEvent> {
    from_json(text, &Parameters::default(), 42).expect("valid submission")
}

fn err(text: &str) -> String {
    from_json(text, &Parameters::default(), 42).expect_err("should have been rejected")
}

#[test]
fn a_submitted_graph_becomes_one_event_carrying_a_dag() {
    let ev = load_ok(FORK);
    assert_eq!(ev.len(), 1);
    assert_eq!(ev[0].samples, 4);
    assert_eq!(ev[0].steps, 4, "the event's step count is the SUBMITTED count");
    let dag = ev[0].dag.as_ref().expect("a submitted event must carry its DAG");
    assert_eq!(dag.steps.len(), 7, "retrieve + 4 declared + measure + return");
}

/// The +1 reindex, and the fork surviving it: both incubate stages must still
/// share a dependency, or the executor cannot overlap them.
#[test]
fn deps_are_reindexed_by_one_and_the_fork_survives() {
    let dag = load_ok(FORK)[0].dag.clone().unwrap();
    assert_eq!(dag.steps[1].deps, vec![0], "a dep-less stage attaches to retrieve");
    assert_eq!(dag.steps[2].deps, vec![1]);
    assert_eq!(dag.steps[3].deps, vec![1], "the fork's second branch lost its dep");
    assert_eq!(dag.steps[4].deps, vec![2, 3]);
    assert_eq!(dag.depth(), 6, "declared depth must count the longest chain, not the stages");
}

#[test]
fn a_declared_duration_reaches_the_dag_and_an_omitted_one_stays_zero() {
    let text = r#"{"experiments":[{"samples":1,"steps":[
        {"kind":"Single/Long","samples":[0],"deps":[],"duration":240.0},
        {"kind":"Multi/Short","samples":[0],"deps":[0]}]}]}"#;
    let dag = load_ok(text)[0].dag.clone().unwrap();
    assert_eq!(dag.steps[1].duration, 240.0);
    assert_eq!(dag.steps[2].duration, 0.0, "an omitted duration must defer to the instrument");
}

#[test]
fn submit_time_and_deadline_come_from_the_file_and_no_stream_overwrites_them() {
    let text = r#"{"experiments":[
        {"samples":1,"submit_time":90.0,"deadline":600.0,"priority":3,
         "steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]},
        {"samples":1,"steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}]}"#;
    let ev = load_ok(text);
    assert_eq!(ev[0].time, 0.0, "events are time-sorted, so the default-0.0 one leads");
    assert_eq!(ev[0].experiment_id, 0);
    assert_eq!(ev[1].time, 90.0);
    assert_eq!(ev[1].deadline, Some(600.0));
    assert_eq!(ev[1].priority, Some(3));
    assert!(ev.iter().all(|e| e.tickets.is_none()));
}

#[test]
fn a_forward_dependency_is_rejected() {
    let text = r#"{"experiments":[{"samples":1,"steps":[
        {"kind":"Multi/Short","samples":[0],"deps":[1]},
        {"kind":"Multi/Short","samples":[0],"deps":[]}]}]}"#;
    assert!(err(text).contains("not earlier"), "{}", err(text));
}

#[test]
fn a_self_dependency_is_rejected() {
    let text = r#"{"experiments":[{"samples":1,"steps":[
        {"kind":"Multi/Short","samples":[0],"deps":[0]}]}]}"#;
    assert!(err(text).contains("not earlier"), "{}", err(text));
}

#[test]
fn an_out_of_range_sample_is_rejected() {
    let text = r#"{"experiments":[{"samples":2,"steps":[
        {"kind":"Multi/Short","samples":[0,5],"deps":[]}]}]}"#;
    assert!(err(text).contains("outside 0..2"), "{}", err(text));
}

#[test]
fn an_unknown_kind_is_rejected_and_names_the_valid_set() {
    let text = r#"{"experiments":[{"samples":1,"steps":[
        {"kind":"centrifuge","samples":[0],"deps":[]}]}]}"#;
    let e = err(text);
    assert!(e.contains("unknown kind 'centrifuge'"), "{e}");
    assert!(e.contains("Single/Long") && e.contains("Multi/Long"), "the error must list the valid kinds: {e}");
}

#[test]
fn zero_samples_no_steps_and_an_empty_file_are_all_rejected() {
    let empty_steps = r#"{"experiments":[{"samples":1,"steps":[]}]}"#;
    let zero = r#"{"experiments":[{"samples":0,"steps":[
        {"kind":"Multi/Short","samples":[0],"deps":[]}]}]}"#;
    assert!(err(empty_steps).contains("no steps"), "{}", err(empty_steps));
    assert!(err(zero).contains("at least 1"), "{}", err(zero));
    assert!(err(r#"{"experiments":[]}"#).contains("no experiments"));
}

/// A step naming no samples cannot be scheduled, and a typo'd field would
/// otherwise be silently dropped by serde.
#[test]
fn an_empty_sample_list_and_an_unknown_field_are_both_rejected() {
    let bare = r#"{"experiments":[{"samples":1,"steps":[
        {"kind":"Multi/Short","samples":[],"deps":[]}]}]}"#;
    let typo = r#"{"experiments":[{"samples":1,"steps":[
        {"kind":"Multi/Short","samples":[0],"deps":[],"durration":5.0}]}]}"#;
    assert!(err(bare).contains("names no samples"), "{}", err(bare));
    assert!(err(typo).contains("durration"), "{}", err(typo));
}

#[test]
fn every_advertised_kind_resolves() {
    for name in CLASSES {
        assert!(kind_from_name(name).is_ok(), "advertised kind '{name}' does not resolve");
    }
}

/// The input format is now the OUTPUT format too, so a field that survives
/// parsing but not writing is a silent wire break, not a compile error.
#[test]
fn a_submission_round_trips_through_json_to_itself() {
    let sub: Submission = serde_json::from_str(FORK).expect("FORK parses");
    let text = serde_json::to_string(&sub).expect("Submission serializes");
    let again: Submission = serde_json::from_str(&text).expect("its own output parses");
    assert_eq!(format!("{again:?}"), format!("{sub:?}"));
}

#[test]
fn many_graphs_load_from_one_file() {
    let one = r#"{"samples":2,"steps":[{"kind":"Multi/Short","samples":[0,1],"deps":[]}]}"#;
    let text = format!(r#"{{"experiments":[{}]}}"#, [one; 12].join(","));
    let ev = load_ok(&text);
    assert_eq!(ev.len(), 12);
    assert!(ev.iter().enumerate().all(|(i, e)| e.experiment_id == i), "ids must be sequential");
}

/// Rebuild slice 3's labels: each one validated, each refusal naming the field.
#[test]
fn a_bad_label_is_refused_by_name() {
    let one = |extra: &str, step: &str| format!(r#"{{"experiments":[{{"samples":2,{extra}"steps":[{{"kind":"Multi/Short","samples":[0,1],"deps":[]{step}}}]}}]}}"#);
    let cases = [
        (one(r#""tickets":0,"#, ""), "tickets must be at least 1"),
        (one(r#""period":0.0,"#, ""), "period 0 must be a positive number of minutes"),
        (one(r#""measure":[2],"#, ""), "measure names sample 2, outside 0..2"),
        (one(r#""measure":[1,1],"#, ""), "measure names sample 1 twice"),
        (one("", r#","max_wait":-1.0"#), "step 0: max_wait -1 must be 0 or more minutes"),
    ];
    for (text, why) in cases {
        assert!(err(&text).contains(why), "{why}: {}", err(&text));
    }
}

#[test]
fn two_periods_under_one_task_are_refused() {
    let job = |t: f64, period: f64| format!(r#"{{"samples":1,"submit_time":{t},"task":"qc","period":{period},"steps":[{{"kind":"Multi/Short","samples":[0],"deps":[]}}]}}"#);
    let text = format!(r#"{{"experiments":[{},{},{}]}}"#, job(0.0, 60.0), job(60.0, 60.0), job(90.0, 90.0));
    assert!(err(&text).contains("experiments 0 and 2 are both task \"qc\" but declare periods 60 and 90"), "{}", err(&text));
}

mod friction;
mod spawn;
mod caps;
