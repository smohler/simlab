//! `--detach` on the Kubernetes fleet: the HOST engine as a Job, so a run outlives the
//! terminal that started it (S-101b). It replaces the compose fleet's `simlab-host` service.
//!
//! The Job runs `deploy/simlab.Dockerfile`'s `simlab` inside the cluster, against
//! `http://server:8000`, so nothing on the laptop has to stay up. Authority does not move:
//! it is the same engine, the same 30 schedulers and the same `Cloud` transport, and only
//! the process's location changes.
//!
//! - **It refuses unless devices are Ready.** A run against an empty fleet submits work that
//!   nobody executes.
//! - **It refuses while a previous detached run is still active**, because replacing the
//!   Job would kill that run.
//! - **The minute is the FLEET's.** `TIME_FACTOR` is read back off the manifest that brought
//!   the devices up (`target/fleet/fleet.json`), so the run cannot disagree with its devices
//!   about how long a minute is. The seed and the budget are this call's.
//! - **The report is the pod's log.** `--down` saves it to `target/fleet/host/report.txt`
//!   before the cluster goes, and a new detach deletes the old report first, so a previous
//!   run's report never passes for the next run's.
//! - **The Job's pods are labelled `simlab.io/part=host`, not `fleet`.** The bring-up's
//!   Ready wait counts only `fleet` pods, so a finished run's pod (never Ready again) cannot
//!   stall a later `up`.

use super::kubectl::{self, k3s_running};
use super::manifest::{container, env, meta};
use super::{NAMESPACE, PART_LABEL, census, lifecycle, state_dir};
use crate::input::Facility;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub const IMAGE: &str = "simlab-host:local";
pub const DOCKERFILE: &str = "deploy/simlab.Dockerfile";
/// The Job, and the name a human types after `kubectl logs job/`.
pub const JOB: &str = "simlab-host";
pub const PARAMS_CONFIG: &str = "simlab-host-params";
/// The run's input, staged by the host beside `demand.json` and `facility.json`.
pub const PARAMS_FILE: &str = "params.json";
pub const PARAMS_DIR: &str = "/etc/simlab-host";
pub const REPORT_FILE: &str = "report.txt";
/// The Job's `simlab.io/part`. Anything but `fleet`; see the module doc.
pub const PART: &str = "host";
/// The queue as the cluster names it: a Job is IN the cluster, so not the relay's 8000.
pub const QUEUE: &str = "http://server:8000";

/// Start the detached run. Returns how many devices it will submit to and where its report
/// will land, as soon as the Job is applied. Waiting for it is the whole thing being avoided.
///
/// Split into small stages only to keep each uncovered wrapper's complexity low enough for
/// CRAP: none of them can run offline.
pub fn detach(stage: &Path, facility: &Facility) -> Result<(usize, PathBuf), String> {
    let devices = ready()?;
    let params = read(&stage.join(PARAMS_FILE))?;
    Ok((devices, launch(&params, facility)?))
}

/// The stale report gone, the image in k3s, the Job applied: where its report will land.
fn launch(params: &str, facility: &Facility) -> Result<PathBuf, String> {
    let report = fresh_report()?;
    install_image()?;
    replace(&manifest(params, facility, fleet_factor()))?;
    Ok(report)
}

fn fresh_report() -> Result<PathBuf, String> {
    let report = report_path()?;
    discard(&report)?;
    Ok(report)
}

fn install_image() -> Result<(), String> {
    lifecycle::image(DOCKERFILE, IMAGE)?;
    kubectl::import(IMAGE)
}

fn fleet_factor() -> Option<f64> {
    fleet_manifest().as_deref().and_then(fleet_time_factor)
}

/// The devices that will execute the run, or why there are none (or why now is not the time).
fn ready() -> Result<usize, String> {
    if !k3s_running() {
        return Err(NO_FLEET.to_string());
    }
    match census::devices_up()? {
        0 => Err(NO_FLEET.to_string()),
        devices => idle().map(|()| devices),
    }
}

const NO_FLEET: &str = "no devices are Ready, so a detached run would submit work to an empty \
     fleet. Bring one up with `--deploy up` first";

/// `Err` while the previous detached run is still running.
fn idle() -> Result<(), String> {
    let args = ["-n", NAMESPACE, "get", "job", JOB, "--ignore-not-found", "-o", "jsonpath={.status.active}"];
    match active(&kubectl::kubectl(&args, None)?) {
        true => Err(STILL_RUNNING.to_string()),
        false => Ok(()),
    }
}

const STILL_RUNNING: &str = "a detached run is still running, and replacing it would kill it. \
     Follow it with `docker exec floci-aws-eks-simlab kubectl -n simlab logs -f job/simlab-host`, \
     or end it with `--deploy down`";

/// The Job's `.status.active`: empty (no Job, or none active) or a pod count.
pub fn active(text: &str) -> bool {
    text.trim().parse::<u32>().is_ok_and(|n| n > 0)
}

/// The old Job (and its pod) deleted and waited for, because a Job's pod template is
/// immutable. Then the params and the new Job are applied.
fn replace(text: &str) -> Result<(), String> {
    let old = ["-n", NAMESPACE, "delete", "job", JOB, "--ignore-not-found", "--cascade=foreground", "--wait=true"];
    kubectl::kubectl(&old, None)?;
    kubectl::apply(text)
}

/// The params ConfigMap and the Job, as one `v1 List`. Pure, so it is pinned without a
/// cluster. `fleet_factor` is the devices' minute; the facility's is only the fallback.
pub fn manifest(params: &str, f: &Facility, fleet_factor: Option<f64>) -> String {
    let mut config = json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": meta(PARAMS_CONFIG),
        "data": {PARAMS_FILE: params}});
    config["metadata"]["labels"] = labels();
    let items = [config, job(&command(f, fleet_factor.unwrap_or(f.time_factor)))];
    json!({"apiVersion": "v1", "kind": "List", "items": items}).to_string()
}

/// The run's command line, in the shape a laptop run would type.
pub fn command(f: &Facility, time_factor: f64) -> Vec<String> {
    let params = format!("{PARAMS_DIR}/{PARAMS_FILE}");
    ["simlab", "-p", &params, "--fidelity", "cloud", "--seed", &f.seed.to_string(),
        "--time-factor", &time_factor.to_string(), "--time-budget", &f.time_budget_secs.to_string()]
        .map(str::to_string).to_vec()
}

/// One pod, never restarted. `backoffLimit: 0` and `restartPolicy: Never` both, because a
/// retried run starts its simulation again from minute 0 on a fleet that already ran half
/// of it (the compose service's `restart: "no"`, for the same reason).
fn job(command: &[String]) -> Value {
    let argv: Vec<&str> = command.iter().map(String::as_str).collect();
    let env = vec![env("SIMLAB_QUEUE", QUEUE), env("SIMLAB_POLICY_FILE", "/tmp/policy"), env("RUST_LOG", "info")];
    let mut host = container("simlab", IMAGE, &argv, env, resources());
    host["workingDir"] = json!("/tmp");
    host["volumeMounts"] = json!([{"name": "params", "mountPath": PARAMS_DIR, "readOnly": true}]);
    let pod = json!({"restartPolicy": "Never", "containers": [host],
        "volumes": [{"name": "params", "configMap": {"name": PARAMS_CONFIG}}]});
    let mut metadata = meta(JOB);
    metadata["labels"] = labels();
    json!({"apiVersion": "batch/v1", "kind": "Job", "metadata": metadata,
        "spec": {"backoffLimit": 0, "template": {"metadata": {"labels": labels()}, "spec": pod}}})
}

pub fn labels() -> Value {
    json!({PART_LABEL: PART, "app": JOB})
}

/// The engine holds the demand, the graph and the history in memory, so it gets more than
/// a device does.
fn resources() -> Value {
    json!({"requests": {"cpu": "100m", "memory": "64Mi"}, "limits": {"memory": "512Mi"}})
}

/// The manifest that brought the devices up, if there is one on disk.
fn fleet_manifest() -> Option<String> {
    std::fs::read_to_string(state_dir().ok()?.join("fleet.json")).ok()
}

/// The devices' `TIME_FACTOR`, read off an applied fleet manifest.
pub fn fleet_time_factor(manifest: &str) -> Option<f64> {
    let list: Value = serde_json::from_str(manifest).ok()?;
    let set = list["items"].as_array()?.iter().find(|i| i["kind"] == "StatefulSet")?;
    let env = set["spec"]["template"]["spec"]["containers"][0]["env"].as_array()?;
    env.iter().find(|e| e["name"] == "TIME_FACTOR")?["value"].as_str()?.parse().ok()
}

/// `<root>/target/fleet/host/report.txt`.
pub fn report_path() -> Result<PathBuf, String> {
    Ok(state_dir()?.join("host").join(REPORT_FILE))
}

/// The Job's log, saved to [`report_path`] if there is a Job (called from `--down`, before
/// the cluster and the log go with it). No Job, or an empty log, writes nothing.
pub fn save_report() -> Result<(), String> {
    match job_exists()? {
        true => save_log(&job_log()?),
        false => Ok(()),
    }
}

fn job_exists() -> Result<bool, String> {
    let found = ["-n", NAMESPACE, "get", "job", JOB, "--ignore-not-found", "-o", "name"];
    Ok(!kubectl::kubectl(&found, None)?.trim().is_empty())
}

fn job_log() -> Result<String, String> {
    kubectl::kubectl(&["-n", NAMESPACE, "logs", &format!("job/{JOB}")], None)
}

/// An empty log writes nothing, so it can never replace a real report with a blank one.
pub fn save_log(log: &str) -> Result<(), String> {
    match log.trim().is_empty() {
        true => Ok(()),
        false => write_report(log),
    }
}

fn write_report(log: &str) -> Result<(), String> {
    let path = report_path()?;
    let dir = path.parent().ok_or("report path has no parent")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    super::archive::replace(dir, &[(REPORT_FILE, log)])
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// A NotFound is already the goal.
fn discard(report: &Path) -> Result<(), String> {
    match std::fs::remove_file(report) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", report.display())),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "hosttests.rs"]
mod hosttests;
