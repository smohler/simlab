//! The conversions with no socket in the way. Moved here with `stamps.rs` at S-39;
//! the wire-level claims stay in `cloudtests.rs`, which reaches these same functions
//! through a stub queue.

use super::*;
use crate::graph::Graph;
use crate::parameters::Parameters;

fn facility(benches: usize, per_bench: usize) -> Graph {
    let p = Parameters { bpa_num: benches, ipb_num: per_bench, ..Default::default() };
    Graph::build(&p)
}

fn op(node: usize) -> Operation {
    Operation {
        node, from: node + 1, transit: 4.5, duration: 30.0, earliest_start: 120.0,
        experiment: 0, measuring: false,
    }
}

/// Every operation `net/bridge/src/lab.rs`'s `KIND_OPS` advertises. `incubate` joined at
/// S-126; before that no `Operation` could ask for it.
const ADVERTISED: [&str; 5] = ["wait", "read", "incubate", "transfer", "dispense"];

/// Every node of the facility names an operation its own device advertises, and the
/// four trait classes do not collapse onto one name.
#[test]
fn the_task_type_follows_the_nodes_traits() {
    let graph = facility(5, 5);
    let mut seen: Vec<&str> = Vec::new();
    for node in &graph.nodes {
        let name = operation_name(node.traits, false);
        assert!(
            ADVERTISED.contains(&name),
            "node {} advertises '{name}', which no device offers", node.id
        );
        if !seen.contains(&name) {
            seen.push(name);
        }
    }
    assert!(seen.len() >= 3, "a 5x5 mixed facility must span operations, got {seen:?}");
}

/// #135: a measurement is a role, not a class. A lab names the types that measure, so the
/// measurement may land on a Single/Short reader or a Multi/Long stacker reader as well as
/// a Single/Long station, and on each of them the fleet must be asked for a `read`. A visit
/// that is NOT the measurement keeps its class's own operation: a Single/Long incubation is
/// still `incubate` (S-126), so a run's op mix never reports a read for an incubation.
/// Storage and trash never measure and always wait.
///
/// Replaces S-126's pin that only a Single/Long node reads the measuring flag, which held
/// while only a Single/Long instrument could measure; on it a measurement on a stacker
/// reader was posted as `dispense`.
#[test]
fn a_measuring_visit_reads_on_every_processing_class() {
    // `every_class` order: Storage, Single/Short, Single/Long, Multi/Short, Multi/Long, Trash.
    let want = [
        ("wait", "wait"),
        ("read", "read"),
        ("incubate", "read"),
        ("transfer", "read"),
        ("dispense", "read"),
        ("wait", "wait"),
    ];
    for (traits, (visiting, measuring)) in crate::graph::every_class().into_iter().zip(want) {
        assert_eq!(operation_name(traits, false), visiting, "{traits:?}, not measuring");
        assert_eq!(operation_name(traits, true), measuring, "{traits:?}, measuring");
    }
}

/// Patience starts at the END of the work, not its start. At 1000 ms per simulated
/// minute a 30-minute operation legitimately runs 30 real seconds, and a timeout that
/// ignored that would declare every long step lost.
#[test]
fn the_operations_own_real_duration_is_not_counted_against_it() {
    assert_eq!(real_cost(op(3), 1000.0), Duration::from_secs(30), "30 min at 1000 ms/min");
    assert_eq!(real_cost(op(3), 1.0), Duration::from_millis(30));
    let free = Operation {
        node: 3, from: 3, transit: 0.0, duration: 0.0, earliest_start: 0.0, experiment: 0,
        measuring: false,
    };
    assert_eq!(real_cost(free, f64::NAN), Duration::ZERO, "an unusable scale adds no patience");
}

/// The message a stalled run stops on has to say WHICH container to go look at, so it
/// carries the device id, not only the task id the operator has never seen.
#[test]
fn a_lost_task_is_reported_by_device_and_by_task() {
    let message = lost("wf-4-op9", op(11), Duration::from_secs(30));
    assert!(message.contains("sim-device-12"), "node 11 is the 12th device: {message}");
    assert!(message.contains("wf-4-op9"), "{message}");
}
