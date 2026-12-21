//! The facility, translated: `Facility` (B-28's `FacilitySpec`, mirrored in
//! [`crate::input`]) becomes a `shared::models::device::lab::LabConfig`.
//!
//! Two things here are load-bearing and neither can be imported, because the bridge
//! deliberately does NOT depend on the host crate (T-211 cut that edge):
//!
//! 1. **The class vocabulary.** A step's kind arrives as a string, the class it names
//!    (`crates/workload/src/protocol/kinds.rs` `CLASSES`), so the six classes are restated in
//!    [`CLASS_OPS`] — ONE table, because a wrong entry produces a plausible number rather
//!    than a failure. An unknown kind is a hard error naming it; a default would silently
//!    run a step on the wrong instrument. A device registers under its class's name too,
//!    the name the host's census reads back (`fidelity::census`, through `kind_from_name`).
//! 2. **The `dist_balance` interpolation.** Re-derived from the host's
//!    `crates/model/src/graph/layout.rs` (`trait_counts` + `adjust_bench_counts_to_sum`).
//!    This is the whole resilience hypothesis: `0.0` = every bench mixed, `1.0` =
//!    each bench specialized. Getting it wrong means distributed mode reports a
//!    number for a facility layout the host never asked for.
//!
//! The six classes are **6** slots, and the first 5 are the host's actual layout axis:
//! `graph::default_node_types()` is 5 `NodeTraits` and `dist_balance` spreads THOSE across
//! benches. One device can advertise two operations: the Single/Long instrument is the
//! random layout's measurement station *and* its incubator ([`MEASURING_SLOT`]). The sixth
//! slot, Single/Short, is laid out only when `node_type_ratios` gives it a share, as the
//! host lays it out ([`laid_out`]).

use crate::input::Facility;
use shared::models::device::lab::{EquipmentEntry, LabConfig};
use shared::models::operation::Operation;

/// Class -> (bench slot, the net operation a step of that class requests). The one table.
///
/// Slots 0-4 index the host's `default_node_types()`, so they decide the bench
/// proportions: 0 Storage, 1 Single/Long, 2 Multi/Short, 3 Multi/Long, 4 Trash. Slot 5 is
/// Single/Short, a single-plate reader (#124), laid out when `node_type_ratios` gives it a
/// share (#128). A device registers under its slot's class name, `Storage` and `Trash` for
/// the two roles, the way the host's `class_label` writes them.
///
/// The operation column MUST equal the host's `stamps::operation_name` for a visit that does
/// not measure, and `workflow::operation` reads it for a submitted STEP while this maps a
/// DEVICE to the op set it advertises. A disagreement is the silent failure this table
/// exists to prevent: a Multi/Long step asking for `Dispense` while the Multi/Long device
/// advertises something else gets scheduled onto whichever other slot happens to list
/// `Dispense`, so the run completes on the wrong instrument class and only the numbers are
/// wrong. `Storage` and `Trash` are both `Wait` because none of the 11 net operations is
/// labware MOTION — nothing is done to the plate, time just passes.
static CLASS_OPS: [(&str, usize, Operation); 6] = [
    ("Storage", 0, Operation::Wait),
    ("Single/Long", 1, Operation::Incubate),
    ("Multi/Short", 2, Operation::Transfer),
    ("Multi/Long", 3, Operation::Dispense),
    ("Trash", 4, Operation::Wait),
    ("Single/Short", 5, Operation::Read),
];

/// The slot whose device also advertises `Read`: the Single/Long station, the random
/// layout's measurement (the host's `MEASUREMENT_TRAITS`). A measurement is a role, not a
/// class: the host posts `read` for it on any class (`stamps::operation_name`), and a
/// submission's implicit measurement stage requests `Read` (`workflow::protocol_steps`).
/// The shared op has one cost, stated rather than hidden: net matches a SUBMITTED step by
/// operation, so a hand-submitted `Single/Short` step on a facility with no Single/Short
/// device is read at a Single/Long station. The host refuses such a week before it is
/// staged (`labweek::check_classes`), and the host's own dispatch names the device.
const MEASURING_SLOT: usize = 1;

/// The slots the layout always lays out: every slot above but Single/Short's.
const SLOTS: usize = 5;

/// The host's `NODE_TYPE_COUNT`, restated: the shares `node_type_ratios` holds, Single/Short's last.
pub const SHARES: usize = 6;

/// The host's `Parameters::node_types`, restated: how many slots a bench lays out. Single/Short's
/// only when it has a share, so a spread above 0 rotates benches through five slots as it did.
fn laid_out(ratios: &[f64; SHARES]) -> usize {
    if ratios[SHARES - 1] > 0.0 { SHARES } else { SLOTS }
}

/// `devices.json` (`cluster::manifest`) names devices this way, 1-based. T-234 looks them
/// up by this convention, and `orchestrator`'s own lab generator used it too before
/// S-25 deleted it — simtile defines the lab now.
const DEVICE_PREFIX: &str = "sim-device-";

/// The whole translation. `bpa_num * ipb_num` devices, benches laid out in order so
/// device `i` of bench `b` is at flat index `b * ipb_num + i` — the only place bench
/// identity survives, since `LabConfig` is flat.
pub fn build(spec: &Facility) -> Result<LabConfig, String> {
    let mut equipment = Vec::with_capacity(spec.bpa_num * spec.ipb_num);
    for bench in 0..spec.bpa_num {
        push_bench(&mut equipment, bench, spec);
    }
    if equipment.is_empty() {
        return Err(format!(
            "facility has no instruments: bpa_num {} x ipb_num {}",
            spec.bpa_num, spec.ipb_num
        ));
    }
    ensure_operation_coverage(&mut equipment);
    Ok(LabConfig::new(format!("sim-facility-{}", spec.seed), equipment))
}

/// A step's kind -> operation. Public because the workflow translation reads kinds off
/// submitted protocol steps and must resolve them through this same table. A kind names its
/// class in any case, spaces around the slash allowed, as the host reads it (issue #34).
pub fn operation_for(kind: &str) -> Result<Operation, String> {
    let wanted: String = kind.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    CLASS_OPS
        .iter()
        .find(|(k, _, _)| k.to_lowercase() == wanted)
        .map(|(_, _, op)| *op)
        .ok_or_else(|| format!("unknown kind '{kind}'; a step names its class: {}", kind_names().join(", ")))
}

/// Every class a step may name, in table order.
pub fn kind_names() -> Vec<&'static str> {
    CLASS_OPS.iter().map(|(k, _, _)| *k).collect()
}

/// Every operation a device in `slot` advertises: its class's, after `Read` on the
/// measuring slot, derived from the table so the set is never listed twice.
fn slot_ops(slot: usize) -> Vec<Operation> {
    let measures = (slot == MEASURING_SLOT).then_some(Operation::Read);
    let own = CLASS_OPS.iter().filter(|(_, s, _)| *s == slot).map(|(_, _, op)| *op);
    measures.into_iter().chain(own).collect()
}

/// The `device_type` for `slot`: its class's name, so the host vocabulary rides through
/// to the device rather than needing a second name table.
fn slot_type(slot: usize) -> &'static str {
    CLASS_OPS.iter().find(|(_, s, _)| *s == slot).map(|(k, _, _)| *k).unwrap_or("unknown")
}

fn push_bench(equipment: &mut Vec<EquipmentEntry>, bench: usize, spec: &Facility) {
    let counts = slot_counts(spec.ipb_num, spec.dist_balance, bench, &spec.node_type_ratios);
    for (slot, &count) in counts.iter().enumerate() {
        for _ in 0..count {
            let id = format!("{DEVICE_PREFIX}{}", equipment.len() + 1);
            equipment.push(EquipmentEntry::new(id, slot_type(slot).to_string(), slot_ops(slot)));
        }
    }
}

/// How many devices of each slot one bench gets — the host's `trait_counts`
/// (`crates/model/src/graph/layout.rs:41`) re-derived: a slot's count interpolates linearly
/// between its fair share (`balance` 0) and the entire bench (`balance` 1, for the
/// single slot `bench % n`, `n` the slots [`laid_out`]). The ratios are the HOST's own
/// (`FacilitySpec::node_type_ratios`, carried since T-242) — they used to be assumed
/// uniform `1/SLOTS`, which is the default but not the parameter, so any other mix
/// built a facility the host never asked for and nothing errored (T-237).
fn slot_counts(ipb: usize, balance: f64, bench: usize, ratios: &[f64; SHARES]) -> Vec<usize> {
    let n = laid_out(ratios);
    let mut counts = vec![0usize; n];
    for (slot, count) in counts.iter_mut().enumerate() {
        let fair_share = ratios[slot] * ipb as f64;
        let specialized = if bench % n == slot { ipb as f64 } else { 0.0 };
        *count = (fair_share * (1.0 - balance) + specialized * balance).round() as usize;
    }
    adjust_to_sum(&mut counts, ipb);
    counts
}

/// The host's `adjust_bench_counts_to_sum` (`layout.rs:54`): rounding must not change
/// the bench size, so each unit of surplus or shortfall lands on the largest slot.
/// `max_by_key` returns the LAST maximum, and that tie-break decides the whole layout
/// when every count rounds to zero — so it is copied, not tidied.
fn adjust_to_sum(counts: &mut [usize], target: usize) {
    let current: usize = counts.iter().sum();
    for _ in current..target {
        if let Some(i) = largest(counts, false) {
            counts[i] += 1;
        }
    }
    for _ in target..current {
        if let Some(i) = largest(counts, true) {
            counts[i] -= 1;
        }
    }
}

fn largest(counts: &[usize], nonzero_only: bool) -> Option<usize> {
    counts
        .iter()
        .enumerate()
        .filter(|&(_, &c)| !nonzero_only || c > 0)
        .max_by_key(|&(_, &c)| c)
        .map(|(i, _)| i)
}

/// Missing operations go on the first device. Started as a copy of the orchestrator's
/// own private coverage pass; that generator is gone (S-25), so this is the only one.
///
/// Not defensive: it FIRES. At `dist_balance` near 1.0 with `bpa_num < SLOTS`, bench
/// `b` builds only slot `b % SLOTS`, so the unbuilt slots have no device at all. An
/// operation no device advertises makes any workflow using it unschedulable, and the
/// kernel then waits forever — the symptom is a hang, not an error.
fn ensure_operation_coverage(equipment: &mut [EquipmentEntry]) {
    for &(_, _, op) in CLASS_OPS.iter() {
        if equipment.iter().any(|e| e.operations.contains(&op)) {
            continue;
        }
        if let Some(device) = equipment.first_mut() {
            device.operations.push(op);
        }
    }
}

#[cfg(test)]
#[path = "labtests.rs"]
mod labtests;
