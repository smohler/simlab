//! Does the fleet that is already up hold THIS facility (S-167)?
//!
//! `fidelity::deployed` finds a fleet by probing `/health` and never asks what it is. MEASURED
//! on a live 100-device fleet: a 5x4 run adopted it and 174 of 207 submissions were refused,
//! because node 4's storage request reached a container registered `liquidslow ([Dispense])`.
//! A count check would have passed — 100 devices, 20 nodes — so this compares per-node TRAITS,
//! and it stops at the FIRST node that disagrees, which for those two facilities is node 1.

use std::collections::HashMap;

use crate::graph::{Graph, Node, NodeTraits, default_node_types};
use crate::parameters::{Parameters, SINGLE_SHORT_SHARE};
use crate::protocol::{FacilitySpec, device_kind};
use crate::transport::device_id;

use super::bridge;

/// `netbridge <dir> --devices`. Named here rather than inlined so the guest's flag and the
/// host's call site are one grep apart.
pub const VERB: &str = "--devices";

/// One running instrument, as the guest's `--devices` reports it. `device_type` is empty for a
/// container carrying no `DEVICE_TYPE`, which is a fleet built before S-124a.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Registered {
    pub device: String,
    pub device_type: String,
    pub operations: Vec<String>,
}

/// The census, keyed by the name the host dispatches to.
type Census<'a> = HashMap<&'a str, &'a Registered>;

/// The 5 instrument classes by the name the FLEET registers them under, in
/// `graph::default_node_types()` order — `net/bridge`'s `lab.rs::slot_type` emits the first
/// kind of each slot, and these are those five. A restatement like `identity.rs`'s
/// `DEVICE_PREFIX`, and one that can only ever misword a message: the verdict below is
/// `device_kind`'s, which is the host's own table.
const SLOT_NAMES: [&str; 5] = ["storage", "measure", "liquid", "liquidslow", "trash"];

/// The random layout's shares as the fleet lays them out: its five slots. A Single/Short share is
/// refused by name rather than dropped, since the fleet has no Single/Short device and would build
/// a facility this run's graph is not.
pub fn fleet_ratios(p: &Parameters) -> Result<[f64; 5], String> {
    let r = p.node_type_ratios;
    if r[SINGLE_SHORT_SHARE] > 0.0 {
        return Err(format!(
            "the fleet builds no Single/Short instrument, but node_type_ratios gives Single/Short a share of {}; \
             set it to 0 for --fidelity cloud",
            r[SINGLE_SHORT_SHARE]
        ));
    }
    Ok([r[0], r[1], r[2], r[3], r[4]])
}

/// Refuse the run unless the fleet already up holds this facility.
///
/// A census that cannot be TAKEN is a note, never a refusal: the adopt path needs no
/// `netbridge` and no local daemon today — `SIMLAB_QUEUE` can name a fleet on another host —
/// and turning a diagnostic's own failure into a refused run would break that.
pub fn agrees(graph: &Graph, spec: &FacilitySpec) -> Result<(), String> {
    match fetch(spec) {
        Ok(fleet) => compare(graph, &fleet),
        Err(why) => {
            crate::journal::say(format!(
                "Note: the fleet's own devices could not be read, so this run's facility was \
                 not checked against them: {why}"
            ));
            Ok(())
        }
    }
}

/// Whether a census can speak for the fleet at `server` AT ALL. It inspects THIS host's
/// containers, so only a fleet addressed here: `SIMLAB_QUEUE` may name another machine, whose
/// devices the local daemon cannot see and which a stale local fleet must not be read as.
pub fn describes(server: &str) -> bool {
    LOCAL_HOSTS.iter().any(|host| server.contains(host))
}

/// The forms an address of this host takes. The probe path only ever produces the first
/// (`bridge::DEFAULT_QUEUE`); the other two are what a hand-set `SIMLAB_QUEUE` spells.
const LOCAL_HOSTS: [&str; 3] = ["127.0.0.1", "localhost", "[::1]"];

/// Every device the fleet has running. Staged with NO demand (`&[]`) for the same reason
/// [`super::logs`] is: this verb opens `facility.json` for nothing at all, and writing an
/// arrivals array it never reads would make the caller generate demand to ask a question.
pub fn fetch(spec: &FacilitySpec) -> Result<Vec<Registered>, String> {
    let exe = bridge::resolve("reading a local fleet's devices (--fidelity cloud)")?;
    let dir = bridge::stage(&[], spec)?;
    parse(&bridge::invoke(&exe, &dir, VERB)?)
}

/// An empty answer is an empty fleet, not a parse error — the same tolerance the log read
/// carries, and here it is also the remote case: a fleet on another host has no local
/// containers to inspect.
fn parse(text: &str) -> Result<Vec<Registered>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(text).map_err(|e| format!("unreadable device census: {e}"))
}

/// The comparison, on the FIRST node the fleet cannot serve.
///
/// An empty census is `Ok`: there is nothing to compare, which is the answer for a fleet
/// addressed on another host. That a probe-discovered fleet has no devices at all is reported
/// by the run's own silence tally, not here.
pub fn compare(graph: &Graph, fleet: &[Registered]) -> Result<(), String> {
    if fleet.is_empty() {
        return Ok(());
    }
    let census: Census = fleet.iter().map(|r| (r.device.as_str(), r)).collect();
    let first = graph.nodes.iter().find_map(|n| disagrees(n, &census).map(|why| (n, why)));
    match first {
        Some((node, why)) => Err(refusal(node, &why, graph.nodes.len(), fleet.len())),
        None => Ok(()),
    }
}

/// Why this node is not served, or `None` when it is. Traits, never the name: `liquid` and
/// `liquidfast` are one instrument, and a run asking for either must accept the other.
fn disagrees(node: &Node, fleet: &Census) -> Option<String> {
    let id = device_id(node.id);
    let Some(found) = fleet.get(id.as_str()) else {
        return Some(format!("the fleet has no {id}"));
    };
    match device_kind(&found.device_type) {
        Ok(traits) if traits == node.traits => None,
        _ => Some(format!("{id} is registered as {}", registered_as(found))),
    }
}

/// What the container says it is, in the host's vocabulary where it has one. A class this
/// facility cannot name is quoted and called that, rather than translated into a guess.
fn registered_as(found: &Registered) -> String {
    if found.device_type.is_empty() {
        return "no DEVICE_TYPE at all".to_string();
    }
    match device_kind(&found.device_type) {
        Ok(traits) => {
            format!("'{}' ({}, {})", found.device_type, traits.display_name(), accepting(found))
        }
        Err(_) => format!("'{}', which is no instrument class this facility has", found.device_type),
    }
}

/// The operations the container will accept. An empty set accepts EVERY one — the client's
/// `DeviceValidator` treats an unset `DEVICE_OPERATIONS` as open — and that is worth saying.
fn accepting(found: &Registered) -> String {
    match found.operations.is_empty() {
        true => "accepting any operation".to_string(),
        false => format!("accepting {}", found.operations.join(", ")),
    }
}

/// The refusal: the node, the traits it needs, what is there instead, and the two counts —
/// 20 instruments against 100 devices is the shape of the mistake.
fn refusal(node: &Node, why: &str, nodes: usize, devices: usize) -> String {
    format!(
        "this run's facility is not the one the fleet already up was built for, so no operation \
         was submitted: node {} (bench {}) needs a {} instrument ({}), but {why}. The fleet \
         holds {devices} devices; this facility has {nodes} instruments. Take the fleet down \
         (`--deploy down`) or run the facility it was built for.",
        node.id,
        node.bench,
        node.traits.display_name(),
        expected_name(node.traits),
    )
}

/// The name the fleet WOULD register this trait combination under. Message wording only.
fn expected_name(traits: NodeTraits) -> &'static str {
    let slot = default_node_types().iter().position(|t| *t == traits);
    slot.map(|i| SLOT_NAMES[i]).unwrap_or("no class the fleet builds")
}

#[cfg(test)]
mod tests;
