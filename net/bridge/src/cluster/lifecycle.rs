//! The fleet's lifecycle on Floci EKS: `build`, `up_healthy`, `down` (contract section 6).
//!
//! The rule the compose path followed still holds: whoever brings the fleet up takes it
//! down, on every path including the failed ones. [`up_healthy`] unwinds a half-up fleet
//! itself; the HOST takes a healthy one down after its run, from a drop guard, by
//! spawning `netbridge <dir> --down`.
//!
//! Each step is bounded. The pod wait is a pure decision ([`kubectl::pending`]) in a loop
//! that takes its probe as a parameter, so the loop itself is tested without a cluster.

use super::aws;
use super::kubectl::{self, k3s_running};
use super::manifest::{Inputs, manifest, replicas};
use super::{
    DOCKERFILE, FLOCI, FLOCI_PREFIX, FLOCI_VOLUME, IMAGE, NAMESPACE, absent_ok, docker_cmd,
    RM, exec, per_pod, relay, remove, root, state_dir,
};
use crate::input::Facility;
use shared::models::device::lab::LabConfig;
use std::process::Stdio;
use std::time::{Duration, Instant};

/// How long the pods get to be Ready once applied.
pub const POD_TIMEOUT: Duration = Duration::from_secs(180);
/// The state and queue Deployments, beside the device pods.
const SERVICE_PODS: usize = 2;

/// `docker build -f deploy/fleet.Dockerfile -t simlab-fleet:local <root>`.
pub fn build() -> Result<(), String> {
    image(DOCKERFILE, IMAGE)
}

/// `docker build -f <dockerfile> -t <tag> <root>`, the fleet's image or the detached host's
/// ([`super::host`]). The build's own output goes to OUR stderr: stdout is the record's,
/// and the build is chatty.
pub fn image(dockerfile: &str, tag: &str) -> Result<(), String> {
    let root = root()?;
    let mut cmd = docker_cmd(&["build", "-f", dockerfile, "-t", tag]);
    cmd.arg(&root).current_dir(&root);
    cmd.stdout(Stdio::from(std::io::stderr())).stderr(Stdio::from(std::io::stderr()));
    let status = cmd.status().map_err(|e| format!("docker build: {e}"))?;
    let failed = || format!("docker build -f {dockerfile} -t {tag} failed ({status})");
    status.success().then_some(()).ok_or_else(failed)
}

/// Build, then bring the whole fleet up and wait for it. The answer is the REAL seconds
/// from Floci's start to the relay answering; the (cached) build is excluded.
pub fn up_healthy(facility: &Facility, lab: &LabConfig) -> Result<f64, String> {
    build()?;
    let started = Instant::now();
    bring_up(facility, lab).map_err(unwind)?;
    Ok(started.elapsed().as_secs_f64())
}

/// Steps 2..9. Split into three stages only to keep each uncovered wrapper's complexity
/// low enough for CRAP: none of them can run offline.
fn bring_up(facility: &Facility, lab: &LabConfig) -> Result<(), String> {
    let url = cloud()?;
    install(&Inputs::local(facility, lab, &url, per_pod()))?;
    relay::start()
}

/// Floci, then the database (its URL is the answer), then the cluster.
fn cloud() -> Result<String, String> {
    aws::floci_up()?;
    let url = aws::rds_up()?;
    aws::eks_up()?;
    Ok(url)
}

/// The image into k3s, the manifest applied, and every pod Ready.
fn install(inputs: &Inputs) -> Result<(), String> {
    kubectl::import(IMAGE)?;
    apply(&manifest(inputs))?;
    wait_ready(SERVICE_PODS + replicas(inputs.lab.equipment.len(), inputs.per_pod), POD_TIMEOUT)
}

/// The OLD device set deleted first (foreground, waited), so every Ready device is
/// running the ConfigMap applied here rather than a previous one; then the record, then
/// the apply.
fn apply(text: &str) -> Result<(), String> {
    let stale = ["-n", NAMESPACE, "delete", "statefulset", "devices", "--ignore-not-found",
        "--cascade=foreground", "--wait=true"];
    kubectl::kubectl(&stale, None)?;
    record(text)?;
    kubectl::apply(text)
}

/// `target/fleet/fleet.json`: the manifest actually applied, kept as evidence.
fn record(text: &str) -> Result<(), String> {
    let dir = state_dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join("fleet.json");
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The reason it never came up, plus the teardown's own reason if that failed too.
fn unwind(why: String) -> String {
    match down() {
        Ok(()) => why,
        Err(also) => format!("{why} (and teardown failed: {also})"),
    }
}

/// Wait for `expected` Ready pods, polling the cluster every second.
pub fn wait_ready(expected: usize, timeout: Duration) -> Result<(), String> {
    wait_with(expected, timeout, Duration::from_secs(1), kubectl::pods)
}

/// [`wait_ready`] with the probe and step injected. A probe `Err` (kubectl itself failing)
/// and a [`kubectl::pending`] `Err` (a pod that has already failed) both end the wait.
pub fn wait_with(
    expected: usize, timeout: Duration, step: Duration, mut pods: impl FnMut() -> Result<String, String>,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    let mut left = vec![format!("(0 of {expected} pods reported)")];
    while Instant::now() < deadline {
        left = kubectl::pending(&pods()?, expected)?;
        if left.is_empty() {
            return Ok(());
        }
        std::thread::sleep(step);
    }
    Err(format!("fleet not Ready after {}s: {}", timeout.as_secs(), left.join(", ")))
}

/// Take everything down, best effort, warning on stderr for each step that failed. `Err`
/// only when Floci or one of its spawned containers is still there afterwards.
/// `simlab-pgdata` (the compose fleet's volume) is never touched. No workflow argument:
/// the archive covers every workflow the fleet ran, not the one staged for the teardown.
pub fn down() -> Result<(), String> {
    let mut warnings = Vec::new();
    if k3s_running() {
        warnings.extend(archive());
        warnings.extend(super::host::save_report().err().map(|e| format!("the detached run's report was not saved: {e}")));
    }
    warnings.extend(relay::stop().err());
    warnings.extend(aws::teardown());
    warnings.extend(remove(FLOCI).err());
    warnings.extend(sweep());
    warnings.extend(absent_ok(exec(&mut docker_cmd(&["volume", "rm", FLOCI_VOLUME]))).err());
    for warning in &warnings {
        eprintln!("warning: {warning}");
    }
    leftover()
}

fn archive() -> Option<String> {
    let failed = super::archive::archive_all().err()?;
    Some(format!("the fleet's stamps and logs were not archived (earlier archives are kept): {failed}"))
}

/// Everything Floci spawned, by name: containers, then their volumes and networks.
fn sweep() -> Vec<String> {
    let filter = format!("name={FLOCI_PREFIX}");
    let kinds: [(&[&str], &[&str]); 3] = [
        (&["ps", "-aq"], &RM),
        (&["volume", "ls", "-q"], &["volume", "rm"]),
        (&["network", "ls", "-q"], &["network", "rm"]),
    ];
    kinds.iter().filter_map(|(list, rm)| sweep_one(list, &filter, rm).err()).collect()
}

fn sweep_one(list: &[&str], filter: &str, rm: &[&str]) -> Result<(), String> {
    let found = exec(docker_cmd(list).args(["--filter", filter]))?;
    let names: Vec<&str> = found.split_whitespace().collect();
    match names.is_empty() {
        true => Ok(()),
        false => absent_ok(exec(docker_cmd(rm).args(&names))),
    }
}

/// `Err` naming whatever of Floci is still standing.
fn leftover() -> Result<(), String> {
    let listed = |name: &str| exec(&mut docker_cmd(&["ps", "-aq", "--filter", &format!("name={name}")]));
    let left = [FLOCI, FLOCI_PREFIX].map(listed).into_iter().collect::<Result<Vec<_>, _>>()?;
    let ids: Vec<&str> = left.iter().flat_map(|l| l.split_whitespace()).collect();
    let standing = || format!("still there after teardown: {}", ids.join(" "));
    ids.is_empty().then_some(()).ok_or_else(standing)
}
