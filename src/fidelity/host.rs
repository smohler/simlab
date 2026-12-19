//! `--detach`: hand the run to a container so it outlives this terminal (S-101b).
//!
//! A `--fidelity cloud` run holds the laptop for as long as the fleet takes. At a realistic
//! `--time-factor` that is hours, and closing the lid — or dropping an ssh session — kills the
//! host half of a run the devices are still executing. So the host half moves into the fleet:
//! `deploy/simlab.Dockerfile` builds this very binary, and this module asks the bridge to start
//! it as the `simlab-host` Kubernetes Job (`net/bridge/src/cluster/host.rs`).
//!
//! **What does NOT move is authority.** The container runs the same engine, the same 30
//! schedulers and the same `Cloud` transport; the fleet still self-drives nothing. Only the
//! process's location changes — which is why this is not a fifth [`super::deploy`] verb. Those
//! four are the fleet's lifecycle and are mirrored in the web UI, where a verb that starts a
//! simulation would be a second name for the run path the app already has
//! (`web/apps/render/deploy.ts`).
//!
//! **The run's minute is the DEPLOY's, not this call's.** The guest reads `TIME_FACTOR` back off
//! the manifest that brought the devices up, so a detached run cannot disagree with its fleet
//! about the length of a minute. What this call contributes is the facility (`params.json`,
//! staged here and handed to the Job as a ConfigMap), the seed and the time budget.

use crate::demand::DemandEvent;
use crate::parameters::Parameters;
use crate::protocol::FacilitySpec;
use super::bridge;

/// The verb, and the third staged file. `demand.json` and `facility.json` are written by
/// [`bridge::stage`] for every verb; this one is the container's own input, and only a
/// detached run has a container that reads a params file.
pub const DETACH: &str = "--detach";
pub const PARAMS_FILE: &str = "params.json";

/// Start the detached run and return what to tell the caller. Returns as soon as the container
/// is created — waiting for it is the whole thing being avoided.
///
/// The two halves are named rather than inlined because the wire half cannot be unit-tested
/// (`SIMLAB_BRIDGE` is process-global and `stubtests.rs` owns the mutex for it), so every `?`
/// left in one function is uncovered branching that the CRAP gate counts against it.
pub fn detach(
    params: &Parameters,
    events: &[DemandEvent],
    spec: &FacilitySpec,
) -> Result<String, String> {
    let exe = bridge::resolve("--detach")?;
    let dir = staged(params, events, spec)?;
    Ok(describe(&ask(&exe, &dir)?))
}

/// The three files the guest reads, in one directory: `demand.json` and `facility.json` from
/// [`bridge::stage`], and the params only a detached run needs.
fn staged(
    params: &Parameters,
    events: &[DemandEvent],
    spec: &FacilitySpec,
) -> Result<std::path::PathBuf, String> {
    let dir = bridge::stage(events, spec)?;
    stage_params(&dir, params)?;
    Ok(dir)
}

fn ask(exe: &std::path::Path, dir: &std::path::Path) -> Result<bridge::Record, String> {
    bridge::read(exe, &bridge::invoke(exe, dir, DETACH)?)
}

/// Beside the two files [`bridge::stage`] wrote, so the guest needs one directory and no
/// flags. Pretty-printed deliberately: this file is the only record of what a run three hours
/// from now was asked to simulate, and it is read by people.
fn stage_params(dir: &std::path::Path, params: &Parameters) -> Result<(), String> {
    let path = dir.join(PARAMS_FILE);
    let text = serde_json::to_string_pretty(params).map_err(|e| format!("{PARAMS_FILE}: {e}"))?;
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Both ways to follow the run, because they answer different questions: the log is live and
/// dies with the cluster, the file is written by `--deploy down` and outlives the fleet.
///
/// An older bridge reports no path at all rather than a wrong one — the field is defaulted, so
/// a missing report is the empty string and saying "somewhere" would be a guess.
fn describe(record: &bridge::Record) -> String {
    let report = match record.report.is_empty() {
        true => "(this netbridge reports no report path)".to_string(),
        false => record.report.clone(),
    };
    format!(
        "Detached: the run is Kubernetes Job `simlab-host`, against {} devices.\n  \
         Follow it:  {FOLLOW}\n  Saved to:   {report} (on --deploy down)",
        record.containers_up
    )
}

/// The live log. k3s runs inside Floci's container and the host has no kubectl, so it is
/// reached the same way the bridge reaches it.
pub const FOLLOW: &str = "docker exec floci-aws-eks-simlab kubectl -n simlab logs -f job/simlab-host";

#[cfg(test)]
#[path = "hosttests.rs"]
mod hosttests;
