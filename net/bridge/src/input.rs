//! Everything the bridge READS: the two paths, and the facility spec.
//!
//! Two invocation forms are accepted on purpose, because the host and the task
//! spec name different ones and both are cheap to honor here (changing the host
//! is not cheap — see the crate doc):
//!
//! * `netbridge --submission <f> --facility <f>` — the two files, named.
//! * `netbridge <dir>` — `<dir>/demand.json` + `<dir>/facility.json`, which is
//!   what `simlab`'s host half stages and spawns. `--docker` is accepted in both.

use std::path::{Path, PathBuf};

pub const DEMAND_FILE: &str = "demand.json";
pub const FACILITY_FILE: &str = "facility.json";
pub const USAGE: &str = "netbridge --submission <f> --facility <f> [--docker] | \
     netbridge <dir> [--docker|--build|--status|--down|--logs|--stamps|--devices|--detach]";

/// The facility, MIRRORED rather than shared: importing the host's `FacilitySpec`
/// would mean a `simlab` path dep, i.e. the coupling the boundary exists to break.
/// Unknown fields are tolerated deliberately — the host adding a parameter must
/// not break an older bridge.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct Facility {
    pub bpa_num: usize,
    pub ipb_num: usize,
    pub dist_balance: f64,
    pub storage_capacity: usize,
    pub fail_rate: f64,
    pub downtime: f64,
    pub sim_duration: f64,
    pub seed: u64,
    /// Real milliseconds per simulated minute. The divisor for every record time.
    pub time_factor: f64,
    pub time_budget_secs: u64,
    /// The host's instrument mix, one share per class slot in `node_type_ratios` order —
    /// storage, Single/Long, Multi/Short, Multi/Long, trash, Single/Short (#128). Five shares
    /// read with Single/Short's at 0, as the host reads them. `lab.rs` lays benches out with
    /// these; assuming the default `[0.2; 5]` builds a different facility at any other ratio
    /// (T-237).
    #[serde(deserialize_with = "node_type_ratios")]
    pub node_type_ratios: [f64; crate::lab::SHARES],
    /// The host's step mix (`Parameters::class_mix`): the weights of the four processing
    /// classes in ITS order — Single/Long, Multi/Short, Multi/Long, Single/Short — which
    /// `demand.rs` draws a synthesized round's class by (#135). Three weights read with the
    /// fourth at 0, as the host reads them; absent, the host's own default, so a facility
    /// file older than the field synthesizes the same rounds it did.
    #[serde(default = "default_class_mix", deserialize_with = "class_mix")]
    pub class_mix: [f64; 4],
    /// Real milliseconds between a device's polls for work (S-119). Defaulted, because a
    /// host older than the parameter must keep working — and 1000 is what the client did
    /// on its own, so the default changes nothing.
    #[serde(default = "default_poll_interval_ms")]
    pub poll_interval_ms: u64,
    /// The host's scheduling policy, by its `simlab` registry name (S-104b). The guest
    /// RANKS nothing — a device executes the operation it is handed — so this is carried
    /// only to be recorded: it becomes a `com.simtile.scheduler` label on every client
    /// service, which is what makes a running fleet say what it was built with.
    /// Defaulted, like `poll_interval_ms`, so a host older than the field still deploys.
    #[serde(default = "default_scheduler")]
    pub scheduler: String,
}

/// The host's `parameters::defaults::default_class_mix`, spelled out for the reason
/// `default_scheduler` below is: equal weight on the three classes of the random layout.
pub fn default_class_mix() -> [f64; 4] {
    [1.0, 1.0, 1.0, 0.0]
}

/// The host's `parameters::mix` reader, restated: 3 weights or 4, nothing else.
fn class_mix<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[f64; 4], D::Error> {
    use serde::{Deserialize, de::Error};
    match Vec::<f64>::deserialize(d)?[..] {
        [a, b, c] => Ok([a, b, c, 0.0]),
        [a, b, c, e] => Ok([a, b, c, e]),
        ref v => Err(D::Error::custom(format!("class_mix has {} weights; give 3 or 4", v.len()))),
    }
}

/// The host's `parameters::ratios` reader, restated: 5 shares or 6, nothing else.
fn node_type_ratios<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[f64; 6], D::Error> {
    use serde::{Deserialize, de::Error};
    match Vec::<f64>::deserialize(d)?[..] {
        [a, b, c, e, t] => Ok([a, b, c, e, t, 0.0]),
        [a, b, c, e, t, s] => Ok([a, b, c, e, t, s]),
        ref v => Err(D::Error::custom(format!("node_type_ratios has {} shares; give 5 or 6", v.len()))),
    }
}

fn default_poll_interval_ms() -> u64 {
    shared::support::config::defaults::DEFAULT_POLL_INTERVAL_MS
}

/// The host's own default (`parameters::defaults::default_scheduler_type`), spelled out
/// rather than imported: importing it would mean the `simlab` path dep the boundary exists
/// to break.
fn default_scheduler() -> String {
    "fcfs".to_string()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Args {
    pub submission: PathBuf,
    pub facility: PathBuf,
    pub docker: bool,
    /// Take the fleet down and do nothing else (S-51). The host spawns this after its
    /// own run, from a drop guard, so it fires on the error paths too.
    pub down: bool,
    /// Build the fleet image, starting nothing (S-105b). The
    /// half of `--docker` that costs minutes, so a deployment can pay it once.
    pub build: bool,
    /// Report the fleet as it stands and change nothing (S-105b).
    pub status: bool,
    /// Print this run's ARCHIVED logs as JSON and change nothing (S-107a). A read, not a
    /// lifecycle verb: the rows outlive the fleet that wrote them, so this is the only
    /// arm that is useful with every container gone.
    pub logs: bool,
    /// Print the RUNNING fleet's instruments and their registered classes as JSON, and change
    /// nothing (S-167). Unlike the two reads below it this asks the daemon, not the volume:
    /// the question is what is up now, and stored rows outlive the fleet that wrote them.
    pub devices: bool,
    /// Print this run's stored task stamps as JSON and change nothing (S-102d). A read, on
    /// the same terms as [`Args::logs`]: the rows outlive the fleet that wrote them, which
    /// is what makes a finished run's metrics reconstructible at all.
    pub stamps: bool,
    /// Start the HOST engine as a container against the fleet that is already up, and return
    /// without waiting for it (S-101b). The one arm that starts a simulation — every other
    /// one brings devices up or reads rows back — and the only one whose work outlives the
    /// process that asked for it.
    pub detach: bool,
}

/// Hand-rolled rather than clap: two flags and one positional, and a bridge that
/// pulled clap could print its own help to stdout and corrupt the record.
pub fn parse(argv: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut a = Args::default();
    let mut it = argv.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--submission" => a.submission = next(&mut it, "--submission")?,
            "--facility" => a.facility = next(&mut it, "--facility")?,
            "--docker" => a.docker = true,
            "--down" => a.down = true,
            "--build" => a.build = true,
            "--status" => a.status = true,
            "--logs" => a.logs = true,
            "--stamps" => a.stamps = true,
            "--devices" => a.devices = true,
            "--detach" => a.detach = true,
            dir if !dir.starts_with('-') => staged(&mut a, dir),
            other => return Err(format!("unknown argument '{other}'; usage: {USAGE}")),
        }
    }
    complete(a)
}

fn next(it: &mut impl Iterator<Item = String>, flag: &str) -> Result<PathBuf, String> {
    it.next().map(PathBuf::from).ok_or_else(|| format!("{flag} needs a path; usage: {USAGE}"))
}

fn staged(a: &mut Args, dir: &str) {
    a.submission = Path::new(dir).join(DEMAND_FILE);
    a.facility = Path::new(dir).join(FACILITY_FILE);
}

fn complete(a: Args) -> Result<Args, String> {
    if a.submission.as_os_str().is_empty() || a.facility.as_os_str().is_empty() {
        return Err(format!("a submission AND a facility are required; usage: {USAGE}"));
    }
    Ok(a)
}

pub fn facility(path: &Path) -> Result<Facility, String> {
    json(path)
}

/// The workflow id every task of this run carries (S-127) — `simtile-<scheduler>-<seed>`,
/// spelled exactly as `simlab`'s `fidelity/queue.rs::workflow` spells it and duplicated for
/// the same reason `default_scheduler` above is: a `simlab` path dep is the coupling this
/// boundary exists to break. The two MUST agree — an archive stored under a different id
/// joins to no stamps, which is the failure S-127 removed rather than a new one.
pub fn workflow(f: &Facility) -> String {
    format!("simtile-{}-{}", f.scheduler, f.seed)
}

/// What the log archive records when `--down` was pointed at a directory holding no
/// facility. The lines are still worth keeping; they just name no run, and `simtile-` is
/// the prefix of every real id, so this cannot be mistaken for one.
pub const UNKNOWN_WORKFLOW: &str = "unknown";

/// How many experiments were ASKED for, which is the numerator of the clamp
/// report. Format-tolerant by design: the host stages a bare `[DemandEvent]`
/// array, a hand-authored submission is `{"experiments":[…]}`, and counting is
/// all this stage needs — the translation of either into jobs is T-231..T-234.
pub fn requested(path: &Path) -> Result<usize, String> {
    let v: serde_json::Value = json(path)?;
    if let Some(rows) = v.as_array() {
        return Ok(rows.len());
    }
    match v.get("experiments").and_then(|e| e.as_array()) {
        Some(rows) => Ok(rows.len()),
        None => Err(format!("{}: expected [..] or {{\"experiments\":[..]}}", path.display())),
    }
}

fn json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}
