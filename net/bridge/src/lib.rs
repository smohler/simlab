//! The guest side of the fidelity boundary: `Record`, defined ONCE.
//!
//! THE CONTRACT (the host half is `simlab`'s `sim/engine/fidelity/bridge.rs`):
//!
//! 1. The host writes two JSON files and spawns `netbridge` pointing at them.
//! 2. `netbridge` writes **one** `Record` as JSON to stdout and exits 0.
//! 3. Everything else the bridge has to say goes to **stderr**. A `println!`
//!    anywhere else in this crate corrupts the boundary, which is why the record
//!    is written by exactly one function ([`emit`]) and that function holds the
//!    only `println!` in the crate.
//!
//! **A `Record` is no longer a run result.** It used to mirror `Results`' twelve
//! aggregate metrics plus one flat `Row` per experiment, because the guest ran its
//! own simulation and those numbers were the answer. It isn't a simulator any more
//! (S-20..S-23) — `engine::run` is the only one, in the host process — so every
//! metric field and `Row` are deleted rather than reported as zero. Reporting them
//! empty is worse than not having them: an empty result is indistinguishable from a
//! facility that did no work.
//!
//! What is left is a **fleet report**: facts about the mechanism, which only the
//! guest side can see. Container count and startup, the wall clock the fleet ran
//! for, kernel message counters, and per-device latency.
//!
//! **Nothing here is in simulated minutes.** Every time in a fleet report is REAL
//! time — `startup_secs`, `wall_clock_secs`, and the latency block are all undivided
//! wall clock, deliberately outside sim time (S-40): latency is the distribution's
//! discovery cost, not something the modelled facility spent.

pub mod clamp;
pub mod cluster;
pub mod demand;
pub mod input;
pub mod lab;
pub mod workflow;

#[cfg(test)]
mod tests;

/// The bridge's whole answer: what the FLEET did, never what the facility did.
///
/// The clamp pair survives the re-cut because it is still the guest's to report —
/// how many experiments the wall-clock budget left room for is a fact about the
/// mechanism, and the host reads it to tell a clamped run from a complete one.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    /// DEVICES Ready (their pod passed `client --probe`) — no longer containers, since the
    /// Kubernetes fleet pools several devices per pod; the name stays because it is the wire
    /// contract. Below the facility's instrument count means the fleet is short of the lab
    /// the host asked for.
    pub containers_up: usize,
    /// Real seconds from bring-up to the queue answering (the image build excluded).
    pub startup_secs: f64,
    /// Real elapsed seconds for the run itself, startup excluded.
    pub wall_clock_secs: f64,
    /// Kernel messages published for this run (B-32).
    pub messages: usize,
    /// Messages the kernel dropped (B-32). Non-zero invalidates the run's timing.
    pub dropped: usize,
    /// One entry per device that handled at least one operation (S-40).
    pub latency: Vec<DeviceLatency>,

    /// What was asked for, before the time budget had a say.
    pub requested_experiments: usize,
    /// What actually ran. Differing from `requested_experiments` IS the clamp.
    pub experiments_run: usize,

    /// Where a DETACHED run will write its report (S-101b) — absolute, on the host
    /// filesystem, empty for every other verb. Only this side can name it: the path is under
    /// the repo root (`cluster::root`), which is this crate's
    /// knowledge, not the host process's.
    #[serde(default)]
    pub report: String,
}

/// One device's share of the round-trip cost, in REAL milliseconds. Total and count
/// rather than a mean, so the fleet-wide mean is recoverable by summing both — a
/// mean of means would be weighted wrong for a device that handled ten times the
/// operations of its neighbour.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DeviceLatency {
    pub device: String,
    pub operations: usize,
    pub total_ms: f64,
}

/// Write the record to stdout, one line, and nothing else ever. The only
/// `println!` in the crate lives here on purpose — see the module contract.
pub fn emit(rec: &Record) -> Result<(), String> {
    let text = serde_json::to_string(rec).map_err(|e| format!("unwritable record: {e}"))?;
    println!("{text}");
    Ok(())
}
