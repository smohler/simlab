//! S-167. Offline throughout: [`compare`] is pure, so every case is a facility and a census
//! built here — no daemon, no bridge, no fleet.

use super::*;
use crate::graph::{SINGLE_SHORT_TRAITS, default_node_types};
use crate::parameters::Parameters;
use crate::protocol::class_label;

/// The names the guest registers its six slots under, in `node_type_ratios` order:
/// `net/bridge`'s `lab.rs` `CLASS_OPS`, restated because neither crate can import the other.
const FLEET_NAMES: [&str; 6] = ["Storage", "Single/Long", "Multi/Short", "Multi/Long", "Trash", "Single/Short"];

fn facility(bpa_num: usize, ipb_num: usize) -> Graph {
    Graph::build(&Parameters { bpa_num, ipb_num, ..Default::default() })
}

/// The census a fleet built FOR `graph` reports: `devices.json` names one device per node
/// in this order, and the guest's `lab.rs` registers each under its own slot's class.
fn census_of(graph: &Graph) -> Vec<Registered> {
    graph.nodes.iter().map(|n| one(&device_id(n.id), class_label(n.traits))).collect()
}

fn one(device: &str, device_type: &str) -> Registered {
    Registered {
        device: device.to_string(),
        device_type: device_type.to_string(),
        operations: Vec::new(),
    }
}

/// The load-bearing pin, and the one that keeps [`census_of`] from being circular: the guest
/// registers each slot under the class's own name, [`FLEET_NAMES`], so each must read back as
/// the slot it stands for and be the name [`census_of`] gives it.
#[test]
fn every_class_the_fleet_registers_reads_back_as_the_slot_it_stands_for() {
    let mut slots = default_node_types();
    slots.push(SINGLE_SHORT_TRAITS);
    assert_eq!(FLEET_NAMES.len(), slots.len(), "one name per slot");
    for (name, traits) in FLEET_NAMES.iter().zip(&slots) {
        let read = kind_from_name(name).expect("the host must know its own classes");
        assert_eq!(read, *traits, "'{name}' reads as another slot");
        assert_eq!(class_label(*traits), *name, "the census names the slot as the fleet does");
    }
}

/// #139: the fleet no longer registers under the instrument words a file once used, and a
/// device that still does is no class this facility has, as a step naming one is refused.
#[test]
fn a_device_registered_under_a_retired_word_is_no_class() {
    let graph = facility(2, 3);
    let mut fleet = census_of(&graph);
    fleet[1].device_type = "measure".to_string();
    let why = compare(&graph, &fleet).expect_err("'measure' names no class");
    assert!(why.contains("'measure', which is no instrument class"), "{why}");
}

#[test]
fn a_fleet_built_for_this_facility_dispatches() {
    for (bpa, ipb) in [(1, 4), (2, 3), (5, 4), (10, 10)] {
        let graph = facility(bpa, ipb);
        let fleet = census_of(&graph);
        assert_eq!(fleet.len(), bpa * ipb, "one device per instrument");
        assert!(compare(&graph, &fleet).is_ok(), "{bpa}x{ipb} must dispatch against its own fleet");
    }
}

/// The MEASURED failure (S-167): a 5x4 run adopted a live 100-device fleet and 174 of 207
/// submissions were refused. 10 instruments per bench puts TWO storage devices first, so the
/// second thing a 4-instrument bench asks for is already the wrong class.
#[test]
fn the_hundred_device_fleet_refuses_the_five_by_four_run_that_would_adopt_it() {
    let deployed = census_of(&facility(10, 10));
    let asked = facility(5, 4);
    let why = compare(&asked, &deployed).expect_err("a 100-device fleet is not a 20-node lab");
    assert!(why.contains("node 1 (bench 0)"), "name the node and its bench: {why}");
    assert!(why.contains("needs a Single/Long instrument, but"), "name the traits: {why}");
    assert!(why.contains("sim-device-2 is registered as 'Storage' (Storage"), "{why}");
    assert!(why.contains("holds 100 devices; this facility has 20 instruments"), "{why}");
    assert!(why.contains("no operation") && why.contains("--deploy down"), "say what to do: {why}");
    // A count check is what would have passed: every device the run addresses exists.
    for node in &asked.nodes {
        let id = device_id(node.id);
        assert!(deployed.iter().any(|r| r.device == id), "{id} is up; only its class is wrong");
    }
}

/// The other direction: a fleet whose later containers never came up. Truncated rather than
/// built small, so the surviving devices agree and the missing one is the only complaint.
#[test]
fn a_device_the_fleet_does_not_have_is_named() {
    let asked = facility(5, 4);
    let mut partial = census_of(&asked);
    partial.truncate(12);
    let why = compare(&asked, &partial).expect_err("8 instruments have no device");
    assert!(why.contains("node 12 (bench 3)"), "the first node past the fleet: {why}");
    assert!(why.contains("the fleet has no sim-device-13"), "name the device: {why}");
    assert!(why.contains("holds 12 devices; this facility has 20 instruments"), "{why}");
}

/// The `SIMLAB_QUEUE` case: a fleet addressed on another host has no containers HERE to
/// inspect, and a run that reaches one must still dispatch.
#[test]
fn an_empty_census_is_not_a_disagreement() {
    let graph = facility(5, 4);
    assert!(compare(&graph, &[]).is_ok(), "nothing to compare is not a mismatch");
}

/// A fleet built before S-124a carries no `DEVICE_TYPE` and registers as `generic_device`,
/// accepting everything. Refused all the same: what it will accept is not what it is.
#[test]
fn a_device_registering_no_class_at_all_is_reported_as_that() {
    let graph = facility(2, 3);
    let mut fleet = census_of(&graph);
    fleet[1].device_type = String::new();
    let why = compare(&graph, &fleet).expect_err("an unregistered device is not an instrument");
    assert!(why.contains("sim-device-2 is registered as no DEVICE_TYPE at all"), "{why}");
    assert!(!why.contains("''"), "an empty name must not be quoted as one: {why}");
    // And a class this facility cannot name is quoted, not guessed.
    fleet[1].device_type = "generic_device".to_string();
    let why = compare(&graph, &fleet).expect_err("no node asks for a generic_device");
    assert!(why.contains("'generic_device', which is no instrument class"), "{why}");
}

/// Traits, never the spelling: `multi / short` and `Multi/Short` are one `NodeTraits`, and a
/// fleet that spelled it the other way is the same fleet.
#[test]
fn a_class_spelled_another_way_still_dispatches() {
    let graph = facility(4, 5);
    let mut fleet = census_of(&graph);
    let renamed = fleet.iter_mut().filter(|r| r.device_type == "Multi/Short").count();
    assert!(renamed > 0, "a 4x5 facility must hold a Multi/Short instrument to rename");
    for row in fleet.iter_mut().filter(|r| r.device_type == "Multi/Short") {
        row.device_type = "multi / short".to_string();
    }
    assert!(compare(&graph, &fleet).is_ok(), "multi / short IS Multi/Short");
}

/// What the container will accept rides along in the message, because an operation refused by
/// a device is how the mismatch surfaced in the first place.
#[test]
fn the_operations_the_device_accepts_are_named() {
    let graph = facility(2, 3);
    let mut fleet = census_of(&graph);
    fleet[0].device_type = "Multi/Long".to_string();
    fleet[0].operations = vec!["dispense".to_string(), "incubate".to_string()];
    let why = compare(&graph, &fleet).expect_err("node 0 is storage, not a Multi/Long handler");
    assert!(why.contains("'Multi/Long' (Multi/Long, accepting dispense, incubate)"), "{why}");
    fleet[0].operations.clear();
    let open = compare(&graph, &fleet).expect_err("still the wrong class");
    assert!(open.contains("accepting any operation"), "an unset list accepts every one: {open}");
}

/// The FIRST disagreement, not a tally: the run stops at one, and a report of 80 wrong devices
/// is a wall of text saying the one thing this says.
#[test]
fn the_refusal_names_one_node() {
    let graph = facility(2, 3);
    let mut fleet = census_of(&graph);
    for row in fleet.iter_mut() {
        row.device_type = "Trash".to_string();
    }
    let why = compare(&graph, &fleet).expect_err("every device is wrong");
    assert_eq!(why.matches("is registered as").count(), 1, "one node, once: {why}");
    assert!(why.contains("node 0 (bench 0)"), "the earliest one: {why}");
}

/// An empty answer is an empty fleet, on the same terms as the log read: the guest prints
/// nothing at all when the daemon lists no containers.
#[test]
fn an_empty_answer_parses_as_an_empty_fleet() {
    assert_eq!(parse("").expect("empty is empty"), Vec::new());
    assert_eq!(parse("  \n ").expect("whitespace is empty"), Vec::new());
    assert_eq!(parse("[]").expect("an empty array too"), Vec::new());
    let why = parse("{not json").expect_err("garbage is not an empty fleet");
    assert!(why.contains("unreadable device census"), "{why}");
}

/// The wire shape the guest writes (`net/bridge/src/cluster/census.rs`), pinned as a literal
/// because neither crate can import the other.
#[test]
fn the_guests_own_json_parses_into_the_census() {
    let text = r#"[{"device":"sim-device-1","device_type":"Storage","operations":["retrieve"]},
        {"device":"sim-device-2","device_type":"","operations":[]}]"#;
    let rows = parse(text).expect("the guest's shape parses");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0], Registered {
        device: "sim-device-1".to_string(),
        device_type: "Storage".to_string(),
        operations: vec!["retrieve".to_string()],
    });
    assert_eq!(VERB, "--devices", "the flag `input.rs` parses; the two cannot import each other");
}

/// A Single/Short share travels to the fleet, and a fleet built for that facility, its readers
/// registered under the class's own name, dispatches; five shares travel as five.
#[test]
fn a_single_short_share_reaches_the_fleet_and_its_census_agrees() {
    let p = Parameters { bpa_num: 2, ipb_num: 10, node_type_ratios: [0.3, 0.2, 0.2, 0.1, 0.1, 0.1], ..Default::default() };
    assert_eq!(crate::fidelity::spec(&p, 7, 1.0, 60).node_type_ratios, p.node_type_ratios);
    let graph = Graph::build(&p);
    let fleet = census_of(&graph);
    assert!(fleet.iter().any(|r| r.device_type == "Single/Short"), "the layout holds readers");
    assert_eq!(compare(&graph, &fleet), Ok(()));
    let wire = serde_json::to_value(crate::fidelity::spec(&Parameters::default(), 7, 1.0, 60)).unwrap();
    assert_eq!(wire["node_type_ratios"].as_array().map(Vec::len), Some(5));
}
