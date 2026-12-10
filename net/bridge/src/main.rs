//! `netbridge`: bring the fleet up on Floci EKS from a staged facility, take it down, and
//! answer the reads about it.
//!
//! It no longer runs simulations. The per-device workers (S-20) and the
//! event→metric conversion (S-21) were a second simulator, re-executing what
//! `engine::run` had already executed; the host engine is the only simulator now.
//!
//! Every verb routes to [`bridge::cluster`] (the Kubernetes fleet), which replaced the
//! docker compose path. The argv and the one-`Record` answer are unchanged, so the host
//! cannot tell which backend it is talking to except by the words it prints.
//!
//! Diagnostics go to stderr — see the crate doc for why that is not a style
//! preference. Errors exit 1 with the reason on stderr and NOTHING on stdout, so
//! the host reports a failed bridge instead of parsing half a record.

use bridge::{Record, cluster, input, lab};

fn main() {
    if let Err(e) = run() {
        eprintln!("netbridge: {e}");
        std::process::exit(1);
    }
}

/// No clock starts here any more: `wall_clock_secs` measured how long the guest's
/// re-enactment took, which was never a fact about the facility.
fn run() -> Result<(), String> {
    dispatch(&input::parse(std::env::args().skip(1))?)
}

/// The verb routing (S-105b), split from [`run`] so it can be TESTED: `run` reads the
/// process's own argv, which a test cannot set, and everything below this line is
/// decided by the parsed flags alone. Lifecycle order, one flag each.
fn dispatch(args: &input::Args) -> Result<(), String> {
    match args {
        a if a.down => cluster::lifecycle::down(),
        a if a.status => status(),
        a if a.logs => read_back(a, cluster::archive::logs),
        a if a.stamps => read_back(a, cluster::archive::stamps),
        a if a.devices => census(),
        a if a.build => build(),
        a if a.detach => detach(a),
        a => start(a),
    }
}

/// The host engine as a Job against the fleet that is up (S-101b, [`cluster::host`]). The
/// staged files are checked first, so a bad stage is refused before any image is built.
/// The record carries the device count and the report's path.
fn detach(args: &input::Args) -> Result<(), String> {
    let facility = staged(args)?;
    let stage = args.facility.parent().ok_or("the staged facility has no directory")?;
    let (containers_up, report) = cluster::host::detach(stage, &facility)?;
    bridge::emit(&Record { containers_up, report: report.display().to_string(), ..Default::default() })
}

/// The workflow id the two run reads name (S-127), read back off the STAGED FACILITY
/// rather than passed as a flag: the host hands the bridge only the stage directory, and
/// `facility.json` already carries the seed and the scheduler the id is made of. A
/// directory holding no facility names no run. `--down` takes none: it archives every
/// workflow the fleet's database holds (`cluster::archive::archive_all`).
fn workflow(args: &input::Args) -> String {
    let id = input::facility(&args.facility).map(|f| input::workflow(&f));
    id.unwrap_or_else(|_| input::UNKNOWN_WORKFLOW.to_string())
}

/// The fleet as it stands, changing nothing (S-105b): how many DEVICES are Ready. No k3s
/// is 0, not an error — a fleet that is down is a state, and `status` reports states.
fn status() -> Result<(), String> {
    bridge::emit(&Record { containers_up: cluster::census::devices_up()?, ..Default::default() })
}

/// One of the two run reads on stdout, as JSON: `--logs` (S-107a) or `--stamps` (S-102d).
/// Live while the cluster is up, from `target/fleet/archive/<workflow>/` after `--down`,
/// and an error naming that path when neither exists — `[]` would read as a run that
/// stored nothing, and "nothing was archived" is a different state to be in.
fn read_back(args: &input::Args, reader: fn(&str) -> Result<String, String>) -> Result<(), String> {
    println!("{}", reader(&workflow(args))?);
    Ok(())
}

/// The running fleet's instruments and the classes they register, on stdout as JSON (S-167).
/// No workflow id: a fleet is one per host, not one per run, and the question is what is up
/// NOW.
fn census() -> Result<(), String> {
    println!("{}", cluster::census::read()?);
    Ok(())
}

/// The fleet image, with nothing started (S-105b). Needs no facility: there is one image
/// whatever the lab. Emits a bare record because the host reads one per invocation.
fn build() -> Result<(), String> {
    cluster::lifecycle::build()?;
    bridge::emit(&Record::default())
}

/// The bring-up half, split from [`run`] only so neither branch carries the other's
/// complexity: `--down` reads no file and needs no facility.
fn start(args: &input::Args) -> Result<(), String> {
    if !args.docker {
        return Err(NO_LOCAL_RUN.to_string());
    }
    bridge::emit(&bring_up(&staged(args)?)?)
}

/// Refused by name rather than emitting a record of a run that did not happen. An
/// empty record reads as a facility that did no work, which is indistinguishable
/// from a real result and far harder to notice than a non-zero exit.
const NO_LOCAL_RUN: &str = "netbridge no longer runs simulations — the engine runs in the \
     host process. Pass --docker to bring the fleet up.";

/// The staged facility, after checking the submission beside it is readable. The cluster
/// needs no experiment count (the host dispatches the experiments itself), but a missing
/// submission is a staging bug and is refused before a minutes-long bring-up starts.
fn staged(args: &input::Args) -> Result<input::Facility, String> {
    input::requested(&args.submission)?;
    input::facility(&args.facility)
}

/// The fleet itself (S-49), left running for whoever addresses the queue — and "running"
/// is a fact when this returns, not a hope: `up_healthy` waits for every pod to be Ready
/// and for the queue to answer through the relay on [`QUEUE`].
///
/// `containers_up` is counted from the cluster (Ready DEVICES, via the device census)
/// rather than from `bpa_num × ipb_num`, so a fleet short of the lab the host asked for
/// reads as short. The remaining `Record` fields stay at their defaults: the experiments
/// run in the host process, so no clamp, wall clock or latency is the guest's to report.
///
/// A fleet left running is the point — the host's engine dispatches against it — and the
/// host takes it back down (S-51).
fn bring_up(facility: &input::Facility) -> Result<Record, String> {
    let lab = lab::build(facility)?;
    let startup_secs = cluster::lifecycle::up_healthy(facility, &lab)?;
    eprintln!("netbridge: fleet Ready on Floci EKS; queue at {QUEUE}");
    Ok(Record { containers_up: cluster::census::devices_up()?, startup_secs, ..Default::default() })
}

/// Where the fleet's task queue listens once it is up: the relay's published port. The
/// host reads it from `SIMLAB_QUEUE` (`fidelity/queue.rs`).
const QUEUE: &str = "http://127.0.0.1:8000";

#[cfg(test)]
#[path = "maintests.rs"]
mod maintests;
