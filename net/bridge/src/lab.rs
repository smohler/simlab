//! The facility, translated: `Facility` (B-28's `FacilitySpec`, mirrored in
//! [`crate::input`]) becomes a `shared::models::device::lab::LabConfig`.
//!
//! Two things here are load-bearing and neither can be imported, because the bridge
//! deliberately does NOT depend on the host crate (T-211 cut that edge):
//!
//! 1. **The kind vocabulary.** Kinds arrive as strings (`crates/workload/src/protocol/kinds.rs` `KINDS`),
//!    so the 7 are restated in [`KIND_OPS`] — ONE table, because a wrong entry
//!    produces a plausible number rather than a failure. An unknown kind is a hard
//!    error naming it; a default would silently run a step on the wrong instrument.
//! 2. **The `dist_balance` interpolation.** Re-derived from the host's
//!    `crates/model/src/graph/layout.rs` (`trait_counts` + `adjust_bench_counts_to_sum`).
//!    This is the whole resilience hypothesis: `0.0` = every bench mixed, `1.0` =
//!    each bench specialized. Getting it wrong means distributed mode reports a
//!    number for a facility layout the host never asked for.
//!
//! The 7 kinds collapse onto **5** slots, because that is the host's actual layout
//! axis: `graph::default_node_types()` is 5 `NodeTraits` and `dist_balance` spreads
//! THOSE across benches. So one device can advertise two operations — a Single/Long
//! instrument is the host's measurement device *and* its incubator (`traits.rs:180`),
//! a Multi/Short one covers `liquid` and `liquidfast`. Grouping by kind instead would
//! give 7 equal shares of a bench where the host gives 5, i.e. a different facility.

use crate::input::Facility;
use shared::models::device::lab::{EquipmentEntry, LabConfig};
use shared::models::operation::Operation;

/// Host node kind -> (bench slot, net operation). The one table.
///
/// Slot is the index into the host's `default_node_types()`, so it decides both the
/// bench proportions and which kinds share an instrument: 0 Single/Short, 1
/// Single/Long, 2 Multi/Short, 3 Multi/Long, 4 Trash. Order within a slot matters
/// once — the first kind names the `device_type`.
///
/// The operation column MUST equal `workflow::operation`'s, which maps a submitted
/// STEP to the op it requests while this maps a DEVICE to the op set it advertises.
/// A disagreement is the silent failure this task exists to prevent: a `liquidslow`
/// step asking for `Dispense` while the `liquidslow` device advertises something else
/// gets scheduled onto whichever other slot happens to list `Dispense`, so the run
/// completes on the wrong instrument class and only the numbers are wrong.
/// `storage` and `trash` are both `Wait` because none of the 11 net operations is
/// labware MOTION — nothing is done to the plate, time just passes.
static KIND_OPS: [(&str, usize, Operation); 7] = [
    ("storage", 0, Operation::Wait),
    ("measure", 1, Operation::Read),
    ("incubate", 1, Operation::Incubate),
    ("liquid", 2, Operation::Transfer),
    ("liquidfast", 2, Operation::Transfer),
    ("liquidslow", 3, Operation::Dispense),
    ("trash", 4, Operation::Wait),
];

/// The host's `NODE_TYPE_COUNT`, restated: the number of distinct slots above.
const SLOTS: usize = 5;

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

/// Kind string -> operation. Public because the workflow translation reads kinds off
/// submitted protocol steps and must resolve them through this same table.
pub fn operation_for(kind: &str) -> Result<Operation, String> {
    KIND_OPS
        .iter()
        .find(|(k, _, _)| *k == kind)
        .map(|(_, _, op)| *op)
        .ok_or_else(|| format!("unknown kind '{kind}'; valid kinds: {}", kind_names().join(", ")))
}

/// Every host kind, in table order.
pub fn kind_names() -> Vec<&'static str> {
    KIND_OPS.iter().map(|(k, _, _)| *k).collect()
}

/// Every operation a device in `slot` advertises — all the kinds that share that
/// instrument, derived from the table so the set is never listed twice. Deduped
/// because two kinds on one slot can request the SAME op (`liquid` and `liquidfast`
/// are both `Transfer`), and a device advertising it twice reads as a table bug.
fn slot_ops(slot: usize) -> Vec<Operation> {
    let mut ops: Vec<Operation> = Vec::new();
    for &(_, s, op) in KIND_OPS.iter() {
        if s == slot && !ops.contains(&op) {
            ops.push(op);
        }
    }
    ops
}

/// The `device_type` for `slot`: its first kind, so the host vocabulary rides through
/// to the device rather than needing a second name table.
fn slot_type(slot: usize) -> &'static str {
    KIND_OPS.iter().find(|(_, s, _)| *s == slot).map(|(k, _, _)| *k).unwrap_or("unknown")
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
/// single slot `bench % SLOTS`). The ratios are the HOST's own
/// (`FacilitySpec::node_type_ratios`, carried since T-242) — they used to be assumed
/// uniform `1/SLOTS`, which is the default but not the parameter, so any other mix
/// built a facility the host never asked for and nothing errored (T-237).
fn slot_counts(ipb: usize, balance: f64, bench: usize, ratios: &[f64; SLOTS]) -> Vec<usize> {
    let mut counts = vec![0usize; SLOTS];
    for (slot, count) in counts.iter_mut().enumerate() {
        let fair_share = ratios[slot] * ipb as f64;
        let specialized = if bench % SLOTS == slot { ipb as f64 } else { 0.0 };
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
    for &(_, _, op) in KIND_OPS.iter() {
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
