//! The JSON/subprocess boundary to `net/bridge` (binary `netbridge`, B-29).
//!
//! THE CONTRACT, so the far side does not have to guess:
//!
//! 1. The host creates a temp directory and writes two files into it —
//!    `demand.json`, the `[DemandEvent]` array verbatim, and `facility.json`, one
//!    `protocol::FacilitySpec`. The guest only COUNTS the events: their plans never leave this
//!    process, because the engine here walks them over the `Cloud` transport (`queue.rs`), so
//!    the array not carrying them (`DemandEvent.dag` is `serde(skip)`) changes no run.
//! 2. The host spawns `netbridge <dir> --docker`. The flag is unconditional since
//!    S-31: `Fidelity::Cloud` is the only arm that reaches here, and the guest
//!    refuses to run without it (`net/bridge/src/main.rs`).
//! 3. The bridge writes ONE `Record` as JSON to **stdout** and exits 0. Anything
//!    on stderr is diagnostic; a non-zero exit is an error the host reports.
//!
//! 4. Whatever THIS RUN brought up, this process takes down — and only that (S-170). The
//!    drop guard, the check deciding whether there is anything of ours to guard, and the
//!    handler covering the path `Drop` misses all live in [`super::teardown`].
//!
//! `Record` is a FLEET report, not a result (S-52b). It used to mirror twelve
//! aggregate metrics and assemble a `Results` out of them, which made sense only
//! while the guest ran its own simulation — a role S-20..S-23 deleted. `net/bridge`
//! does not link `simlab`, so nothing over there ever walked an experiment to have
//! metrics about, and every one of those twelve fields would now arrive as a zero
//! indistinguishable from a facility that did no work.
//!
//! So this module brings a fleet up and hands the run to [`super::queue`], which is
//! the only simulator (S-41c): the engine in THIS process over the `Cloud` transport,
//! whose `Results` are the engine's own — rows, failures and timeline included. What
//! the record adds is the two facts the host cannot see for itself, how many device
//! containers answered and how long they took to.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::demand::DemandEvent;
use crate::parameters::Parameters;
use crate::protocol::FacilitySpec;
use crate::transport::progress;
use super::Run;
use super::teardown::{self, Fleet};

/// Env override, checked before anything else.
pub const BRIDGE_ENV: &str = "SIMLAB_BRIDGE";
/// The bridge binary's name, in `target/{debug,release}` and on `PATH`.
pub const BRIDGE_BIN: &str = "netbridge";
pub const DEMAND_FILE: &str = "demand.json";
pub const FACILITY_FILE: &str = "facility.json";

/// What a cloud run that brings its own fleet up calls itself when it is refused (#6).
const CLOUD_RUN: &str = "--fidelity cloud with no fleet up";

/// The two fleet facts the host reads, of the eight `net/bridge` emits (the rest —
/// `wall_clock_secs`, `messages`, `dropped`, `latency` and the clamp pair — are the
/// guest's defaults now that the experiments run here).
///
/// `containers_up` is COUNTED by the guest (Ready devices, K per pod), never computed
/// from `bpa_num × ipb_num`, so a fleet short of the lab the host asked for reads as
/// short. `startup_secs` is REAL seconds, deliberately outside sim time (S-40).
///
/// No `deny_unknown_fields`: it was on this struct through B-28 and made every real
/// bridge run fail `unknown field 'total'`, invisibly, because every test drove a stub
/// printing exactly the fields the host read. Extra fields are the normal case at this
/// boundary; strictness belongs on the emitting side, which owns the contract (T-230).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    pub containers_up: usize,
    pub startup_secs: f64,
    /// Where a DETACHED run will write its report (S-101b), absolute and on this machine.
    /// Read only by [`super::host`]; empty for every other verb. Defaulted because a
    /// `netbridge` older than the field must still deploy — the same tolerance the guest's
    /// unknown-field handling gives in the other direction.
    #[serde(default)]
    pub report: String,
}

/// Bring a fleet up, run the engine over it, take it down. The bring-up is the guest's
/// (it owns the cluster and docker); the run is [`super::queue`]'s, because the
/// engine only ever runs in this process.
pub(super) fn run(
    params: &Parameters,
    events: &[DemandEvent],
    spec: &FacilitySpec,
) -> Result<Run, String> {
    // The engine is resolved FIRST, before anything is staged or spawned: whether this
    // build has one is a `#[cfg]`, and a fleet brought up only to be refused afterwards
    // cost 4 minutes 12 seconds of silence for an answer known at compile time (S-170).
    let engine = engine()?;
    // Then the checkout (#6), before the progress sink says a fleet is on its way.
    super::checkout::require(CLOUD_RUN)?;
    // Said BEFORE the call that blocks for minutes, and after the refusal above so a build
    // with no transport still announces nothing (S-169). The sink is armed with the facility
    // here rather than in `queue`, which is not reached until the fleet is already up: a live
    // view can then draw the lab it is waiting for instead of polling `null`.
    progress::deploying(&crate::graph::Graph::build(params), spec.bpa_num * spec.ipb_num);
    // `_fleet` is held across the run below: the guest brings the fleet up, and this
    // process is the one that knows when the run is over (S-51). `Option`, because a
    // fleet that was already up is not this run's to take down.
    let (report, _fleet) = bring_up(events, spec)?;
    let mut run = engine(params, events, spec)?;
    run.fleet = Some(report);
    Ok(run)
}

/// The fleet and its report, with the teardown guard the caller must keep alive for as
/// long as it intends to address the fleet — `None` when the fleet was already up, which
/// makes it somebody else's to take down ([`teardown::guard`]).
pub(super) fn bring_up(
    events: &[DemandEvent],
    spec: &FacilitySpec,
) -> Result<(Record, Option<Fleet>), String> {
    let exe = resolve(CLOUD_RUN)?;
    let dir = stage(events, spec)?;
    let fleet = teardown::guard(&exe, &dir);
    Ok((read(&exe, &invoke(&exe, &dir, UP)?)?, fleet))
}

/// Where the fleet the guest just brought up publishes its queue — the port the
/// `simlab-queue` relay publishes on the Mac. `SIMLAB_QUEUE` addresses
/// a fleet somebody else started; this addresses ours.
///
/// `pub(super)` since S-129: it is also the address `fidelity::deployed` PROBES, because a
/// fleet already holding this port is one this process must address instead of duplicating.
#[cfg(feature = "cloud")]
pub(super) const DEFAULT_QUEUE: &str = "http://127.0.0.1:8000";

/// What will address the fleet once it is up, as a VALUE — so [`run`] can find out whether
/// this build has one before it spends minutes bringing a fleet up for it.
type Engine = fn(&Parameters, &[DemandEvent], &FacilitySpec) -> Result<Run, String>;

#[cfg(feature = "cloud")]
fn engine() -> Result<Engine, String> {
    Ok(|p, events, spec| super::queue::run(p, events, spec, DEFAULT_QUEUE.to_string()))
}

/// A build with no `Cloud` transport has no way to address a fleet, so it refuses BEFORE
/// one is staged, spawned or built. It used to bring the fleet up and refuse after, on the
/// reasoning that the fleet report is the half of `--fidelity cloud` that works here —
/// which measured 4m12s of silence, and cost a 20-device fleet it had adopted (S-170).
#[cfg(not(feature = "cloud"))]
fn engine() -> Result<Engine, String> {
    Err(NO_CLOUD.to_string())
}

/// Says that nothing happened. The old sentence ended "The fleet has been taken down",
/// which was true only while the refusal came second. The bring-up half is still reachable
/// on this build, by name and with no guard, through `--deploy up`.
#[cfg(not(feature = "cloud"))]
const NO_CLOUD: &str = "this binary has no cloud transport, so --fidelity cloud cannot \
     address a fleet — rebuild with `--features cloud`. No fleet was built or touched.";

/// The verb that brings a fleet up. Unconditional since S-31 — `Fidelity::Cloud` is the
/// only arm that reaches here and the guest refuses to run without it — and named since
/// S-105b, where it became one of four ([`super::deploy`]).
pub(super) const UP: &str = "--docker";

/// The verb that reports the fleet and changes nothing. Named here beside [`UP`] so the
/// ownership check and [`super::deploy`]'s `status` verb cannot drift onto two spellings.
pub(super) const STATUS: &str = "--status";

/// The record the guest wrote, or a default one when it wrote nothing. `--down` emits no
/// record at all (there is no fleet left to report), and a deploy verb still has to
/// return something: an empty stdout is silence, not a failure.
pub(super) fn read(exe: &Path, text: &str) -> Result<Record, String> {
    if text.trim().is_empty() {
        return Ok(Record::default());
    }
    serde_json::from_str(text.trim())
        .map_err(|e| format!("{}: unreadable bridge record: {e}", exe.display()))
}

/// One documented order: `SIMLAB_BRIDGE`, then the checkout's `target/{debug,release}/netbridge`,
/// then each `PATH` entry. A missing bridge is an error naming what was tried —
/// never a quiet degradation to an in-process run.
///
/// Only in a source checkout (#6): the fleet's image is built from one and its state is kept
/// there, so without one `what` (the caller's name for itself) is refused by name before any
/// bridge is looked for. A bridge found on `PATH` would only fail later, on a missing file.
pub(super) fn resolve(what: &str) -> Result<PathBuf, String> {
    let named = named_candidates(&super::checkout::require(what)?);
    let on_path = path_candidates();
    match named.iter().chain(on_path.iter()).find(|p| p.is_file()) {
        Some(hit) => Ok(hit.clone()),
        None => Err(not_found(&named)),
    }
}

fn named_candidates(root: &Path) -> Vec<PathBuf> {
    if let Ok(p) = std::env::var(BRIDGE_ENV) {
        return vec![PathBuf::from(p)];
    }
    let target = std::env::var("CARGO_TARGET_DIR").unwrap_or_else(|_| "target".to_string());
    let target = root.join(target);
    vec![target.join("debug").join(BRIDGE_BIN), target.join("release").join(BRIDGE_BIN)]
}

fn path_candidates() -> Vec<PathBuf> {
    let Some(path) = std::env::var_os("PATH") else { return Vec::new() };
    std::env::split_paths(&path).map(|d| d.join(BRIDGE_BIN)).collect()
}

fn not_found(named: &[PathBuf]) -> String {
    let tried: Vec<String> = named.iter().map(|p| p.display().to_string()).collect();
    format!(
        "the `{BRIDGE_BIN}` bridge binary was not found, so --fidelity cloud \
         cannot run. Tried: {} (and every PATH entry). Set {BRIDGE_ENV}=<path> or \
         build it with `cargo build -p bridge`.",
        tried.join(", ")
    )
}

/// The temp dir is named per-process so concurrent runs do not collide, and is
/// deliberately LEFT BEHIND: on a bridge failure those two files are the evidence.
/// ponytail: no reaper, add one if a long-lived server ever calls this per request.
pub(super) fn stage(events: &[DemandEvent], spec: &FacilitySpec) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("simlab-bridge-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    write(&dir.join(DEMAND_FILE), &events)?;
    write(&dir.join(FACILITY_FILE), spec)?;
    Ok(dir)
}

fn write<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string(value).map_err(|e| format!("{}: {e}", path.display()))?;
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

pub(super) fn invoke(exe: &Path, dir: &Path, verb: &str) -> Result<String, String> {
    let out = Command::new(exe)
        .arg(dir)
        .arg(verb)
        .output()
        .map_err(|e| format!("{}: {e}", exe.display()))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{} exited {}: {}", exe.display(), out.status, why.trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

// The `Fleet` drop guard, the ownership check that decides whether to build one, and the
// `--down` invocation they share moved to `teardown.rs` at S-170 — behaviour-preserving
// apart from the new check itself. They are one subject (who takes a fleet down, on which
// paths, and whose fleet it is) and that subject is the whole of that module.
