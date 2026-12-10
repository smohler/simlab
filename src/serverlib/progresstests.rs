//! The wire shape the live view reads, pinned here because the browser's poller depends on
//! three things that a serde attribute could silently change: `graph` absent unless asked for,
//! the counters always present, and the visit fields named as the canvas reads them.
//!
//! Asserted against a `Run` rather than the process slot: every `Cloud` in the suite arms that
//! slot, so its contents are not this test's to claim (see `transport::progress`).

use super::*;
use crate::graph::Graph;
use crate::parameters::Parameters;
use crate::transport::progress::Run;
use crate::transport::{Completion, Operation, Settled};

fn facility() -> Graph {
    Graph::build(&Parameters { bpa_num: 2, ipb_num: 4, ..Default::default() })
}

fn recorded() -> Run {
    let mut run = Run::new(&facility());
    let op = Operation {
        node: 3, from: 1, transit: 4.0, duration: 30.0, earliest_start: 60.0, experiment: 9,
        measuring: false,
    };
    run.submitted(op);
    run.settled(op, &Settled::Done(Completion { arrival: 64.0, departure: 94.0, idle: 0.0 }));
    run
}

#[test]
fn the_counters_are_always_present_and_the_graph_is_not() {
    let body = serde_json::to_string(&recorded().snapshot(false)).expect("serialize");
    for key in ["phase", "elapsed_secs", "submitted", "completed", "refused", "active", "done"] {
        assert!(body.contains(&format!("\"{key}\"")), "{key} missing from {body}");
    }
    assert!(!body.contains("\"graph\""), "the graph travelled unasked: {body}");
}

/// The names the canvas reads. A rename here draws dots at the wrong nodes, or none at all,
/// and it would not fail any Rust test that did not look at the JSON.
#[test]
fn a_visit_names_its_node_experiment_and_three_stamps() {
    let body = serde_json::to_string(&recorded().snapshot(false)).expect("serialize");
    for key in ["node", "experiment", "arrival", "departure", "idle"] {
        assert!(body.contains(&format!("\"{key}\"")), "{key} missing from {body}");
    }
}

#[test]
fn asking_for_the_graph_puts_the_facility_on_the_wire() {
    let body = serde_json::to_string(&recorded().snapshot(true)).expect("serialize");
    assert!(body.contains("\"graph\""));
    assert!(body.contains("\"nodes\""), "the layout needs the node list: {body}");
}

/// `null`, not an empty record: "nothing has run here" and "a run has submitted nothing yet"
/// are different facts, and a live view that conflates them says the fleet is idle when the
/// truth is that it was never asked.
///
/// Which is why the zeroes are no longer ambiguous either (S-169). A run whose fleet is still
/// coming up has the same five zero counters as one that just began its walk, and for the
/// minutes a bring-up takes that was the whole answer; `phase` is what separates them, so both
/// halves of the distinction are pinned here.
#[test]
fn an_unarmed_process_answers_null_rather_than_zeroes() {
    let absent: Option<Snapshot> = None;
    assert_eq!(serde_json::to_string(&absent).expect("serialize"), "null");

    let deploying = serde_json::to_string(&Run::deploying(&facility()).snapshot(false));
    let body = deploying.expect("serialize");
    assert!(body.contains("\"phase\":\"deploying\""), "zeroes with no state to read: {body}");
    assert!(body.contains("\"submitted\":0"), "a bring-up cannot have submitted work: {body}");
}
