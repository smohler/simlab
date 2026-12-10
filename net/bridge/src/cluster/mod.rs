//! The fleet on Kubernetes: Floci's EKS (a k3s container) with Floci's RDS behind it. It
//! replaced a generated docker compose file (deleted; see `run/` in history).
//!
//! Every host verb keeps its spelling and its one-`Record` answer; what moved is the
//! machinery behind it. The pieces, in bring-up order:
//!
//! - [`aws`]: Floci itself, the RDS postgres and the EKS cluster, through the `aws` CLI.
//! - [`kubectl`]: everything inside k3s, always as `docker exec -i <k3s> kubectl` — k3s
//!   carries its own kubeconfig and the host has no kubectl (and needs none).
//! - [`manifest`]: the fleet's objects as ONE pure function of the facility, pinned by
//!   `manifesttests.rs`.
//! - [`relay`]: a named socat container that puts the queue back on `127.0.0.1:8000`,
//!   because the Docker Desktop VM cannot route to a container IP.
//! - [`census`] and [`archive`]: the reads (`--devices`, `--status`, `--stamps`, `--logs`).
//! - [`lifecycle`]: `build`, `up_healthy`, `down`, sequenced and bounded.
//! - [`host`]: `--detach`, the host engine as a Job against the fleet that is up.
//!
//! This file holds the names (section 0 of the fleet-move contract) and the one command
//! runner every wrapper goes through, so a failed command reads the same everywhere.

pub mod archive;
pub mod aws;
pub mod census;
pub mod host;
pub mod kubectl;
pub mod lifecycle;
pub mod manifest;
pub mod relay;

use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{Duration, Instant};

/// The one image every container in the fleet runs, named by its command.
pub const IMAGE: &str = "simlab-fleet:local";
/// Its Dockerfile, relative to the repo root (which is also the build context).
pub const DOCKERFILE: &str = "deploy/fleet.Dockerfile";
/// Floci's own container, image (pinned, never `:latest`) and state volume.
pub const FLOCI: &str = "simlab-floci";
pub const FLOCI_IMAGE: &str = "floci/floci:2.5.0";
pub const FLOCI_VOLUME: &str = "simlab-floci-data";
/// The EKS cluster and what creating it takes. Floci validates the subnets.
pub const CLUSTER: &str = "simlab";
pub const ROLE: &str = "arn:aws:iam::000000000000:role/eks";
pub const SUBNETS: &str = "subnet-default-us-east-1-a,subnet-default-us-east-1-b";
/// What Floci names the k3s container behind [`CLUSTER`]. A Floci internal, kept here.
pub const K3S: &str = "floci-aws-eks-simlab";
/// What a Floci-spawned resource's name starts with; the teardown sweeps by it.
pub const FLOCI_PREFIX: &str = "floci-aws-";
/// The RDS instance and its credentials. Local-only: nothing outside the laptop sees them.
pub const DB_INSTANCE: &str = "simlab-pg";
pub const DB_USER: &str = "simlab";
/// NOT A SECRET: a fixed dummy for the postgres the local Floci emulator spawns, which dies
/// with the fleet; it guards no real database and is safe to publish.
pub const DB_PASSWORD: &str = "simlab-local";
pub const DB_NAME: &str = "simlab";
/// The namespace and the label every object carries.
pub const NAMESPACE: &str = "simlab";
pub const PART_LABEL: &str = "simlab.io/part";
pub const PART: &str = "fleet";
/// The relay container that publishes the queue on the Mac.
pub const RELAY: &str = "simlab-queue";

/// Environment overrides, each read on the bridge process.
pub const DOCKER_ENV: &str = "SIMLAB_DOCKER";
pub const AWS_ENV: &str = "SIMLAB_AWS";
pub const ENDPOINT_ENV: &str = "SIMLAB_AWS_ENDPOINT";
pub const DEFAULT_ENDPOINT: &str = "http://localhost:4566";
pub const ROOT_ENV: &str = "SIMLAB_ROOT";
pub const PER_POD_ENV: &str = "SIMLAB_DEVICES_PER_POD";
/// Devices per pod (K) when [`PER_POD_ENV`] is unset, unparseable or zero.
pub const DEFAULT_PER_POD: usize = 5;

/// The docker binary: `$SIMLAB_DOCKER`, else `docker`.
pub fn docker() -> String {
    std::env::var(DOCKER_ENV).unwrap_or_else(|_| "docker".to_string())
}

/// The repo root: `$SIMLAB_ROOT`, else the nearest ancestor of the cwd holding
/// [`DOCKERFILE`]. The host spawns the bridge from the root for every documented call.
pub fn root() -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var(ROOT_ENV) {
        return Ok(PathBuf::from(path));
    }
    let cwd = std::env::current_dir().map_err(|e| format!("no working directory: {e}"))?;
    let found = cwd.ancestors().find(|d| d.join(DOCKERFILE).is_file());
    let why = || format!("{DOCKERFILE} not found in {} or any parent; set {ROOT_ENV}", cwd.display());
    found.map(PathBuf::from).ok_or_else(why)
}

/// `<root>/target/fleet/`: the last applied manifest and the per-run archives.
pub fn state_dir() -> Result<PathBuf, String> {
    Ok(root()?.join("target").join("fleet"))
}

/// K from its env text. Pure, so the fallback is testable without touching the env.
pub fn per_pod_from(text: Option<&str>) -> usize {
    match text.and_then(|t| t.trim().parse::<usize>().ok()) {
        Some(k) if k > 0 => k,
        _ => DEFAULT_PER_POD,
    }
}

/// K for this process.
pub fn per_pod() -> usize {
    per_pod_from(std::env::var(PER_POD_ENV).ok().as_deref())
}

/// Run `cmd` to completion: its stdout, or a reason naming the command line.
pub fn exec(cmd: &mut Command) -> Result<String, String> {
    let out = cmd.output().map_err(|e| format!("{}: {e}", line(cmd)))?;
    outcome(cmd, out)
}

/// A finished command's stdout, or `<bin> <args> failed (<status>): <stderr|stdout>`.
pub fn outcome(cmd: &Command, out: Output) -> Result<String, String> {
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let reason = if stderr.trim().is_empty() { stdout } else { stderr };
    Err(format!("{} failed ({}): {}", line(cmd), out.status, reason.trim()))
}

/// The command as it would be typed, for error text.
fn line(cmd: &Command) -> String {
    let args = cmd.get_args().map(|a| a.to_string_lossy().into_owned());
    std::iter::once(cmd.get_program().to_string_lossy().into_owned())
        .chain(args)
        .collect::<Vec<_>>()
        .join(" ")
}

/// A `docker` command with `args`.
pub fn docker_cmd(args: &[&str]) -> Command {
    let mut cmd = Command::new(docker());
    cmd.args(args);
    cmd
}

/// Whether container `name` exists AND is running. Anything else — absent, exited, or a
/// daemon that did not answer — is `false`, which every caller reads as "not up".
pub fn running(name: &str) -> bool {
    let probe = exec(&mut docker_cmd(&["inspect", "-f", "{{.State.Running}}", name]));
    probe.is_ok_and(|text| text.trim() == "true")
}

/// How every container here is removed. `-v` because Floci's spawns declare anonymous
/// volumes (k3s: `/var/lib/rancher/k3s` and three more, holding the imported image; RDS
/// postgres: its data dir) whose hash names no later `name=floci-aws-` sweep can find. Only
/// ANONYMOUS volumes go with `-v`; a named one such as [`FLOCI_VOLUME`] is never touched.
pub const RM: [&str; 3] = ["rm", "-f", "-v"];

/// `docker rm -f -v name`, where an absent container is already the goal.
pub fn remove(name: &str) -> Result<(), String> {
    absent_ok(exec(docker_cmd(&RM).arg(name)))
}

/// A removal that failed only because the thing was never there is a success.
pub fn absent_ok(result: Result<String, String>) -> Result<(), String> {
    match result {
        Err(why) if why.to_lowercase().contains("no such") => Ok(()),
        other => other.map(|_| ()),
    }
}

/// Poll `probe` every `step` until it says `true`, for at most `timeout`. An `Err` from the
/// probe is a NOT-YET (a service still starting refuses connections), kept as the reason
/// the timeout reports.
pub fn until_every(
    timeout: Duration, step: Duration, what: &str, mut probe: impl FnMut() -> Result<bool, String>,
) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    let mut last = String::from("never answered");
    while Instant::now() < deadline {
        match probe() {
            Ok(true) => return Ok(()),
            Ok(false) => last = "not yet".to_string(),
            Err(why) => last = why,
        }
        std::thread::sleep(step);
    }
    Err(format!("{what} not ready after {}s: {last}", timeout.as_secs()))
}

/// [`until_every`] at the one-second step every bring-up wait uses.
pub fn until(
    timeout: Duration, what: &str, probe: impl FnMut() -> Result<bool, String>,
) -> Result<(), String> {
    until_every(timeout, Duration::from_secs(1), what, probe)
}

#[cfg(test)]
#[path = "manifesttests.rs"]
mod manifesttests;

#[cfg(test)]
#[path = "clustertests.rs"]
mod clustertests;

/// The `deploy/` images, pinned as text. Moved here from `run/` when that tree was deleted.
#[cfg(test)]
#[path = "imagetests.rs"]
mod imagetests;
