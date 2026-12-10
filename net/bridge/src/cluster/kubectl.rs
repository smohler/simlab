//! Everything inside k3s, as `docker exec -i floci-aws-eks-simlab kubectl ...`.
//!
//! Not a host kubectl: k3s writes its own kubeconfig inside its container, and the one
//! `aws eks update-kubeconfig` writes gets HTTP 401 from Floci's k3s (measured in the
//! spike). Exec'ing in needs no kubeconfig, no host binary and no mise pin.
//!
//! The two parsers at the bottom are pure, because the decisions they make — is this
//! fleet Ready, has it already failed, which device pods are serving — are the ones worth
//! pinning, and the commands around them are not testable offline.

use super::{K3S, NAMESPACE, PART, PART_LABEL, docker, docker_cmd, exec, outcome, running};
use std::io::Write;
use std::process::{ChildStdin, ChildStdout, Command, Stdio};

/// `kubectl args`, with `stdin` fed in when given (`apply -f -`).
pub fn kubectl(args: &[&str], stdin: Option<&str>) -> Result<String, String> {
    let mut cmd = docker_cmd(&["exec", "-i", K3S, "kubectl"]);
    cmd.args(args);
    match stdin {
        None => exec(&mut cmd),
        Some(text) => fed(cmd, text),
    }
}

fn fed(mut cmd: Command, text: &str) -> Result<String, String> {
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("{}: {e}", docker()))?;
    feed(child.stdin.take(), text)?;
    outcome(&cmd, child.wait_with_output().map_err(|e| format!("kubectl: {e}"))?)
}

/// Write `text` and CLOSE the pipe (dropping it), or the child waits for more forever.
fn feed(pipe: Option<ChildStdin>, text: &str) -> Result<(), String> {
    let mut pipe = pipe.ok_or("kubectl: no stdin")?;
    pipe.write_all(text.as_bytes()).map_err(|e| format!("kubectl stdin: {e}"))
}

/// Whether the k3s container is up at all. Every read asks this first.
pub fn k3s_running() -> bool {
    running(K3S)
}

/// The API server's own readiness answer.
pub fn api_ready() -> Result<bool, String> {
    Ok(kubectl(&["get", "--raw=/readyz"], None)?.trim() == "ok")
}

/// `docker save image | docker exec -i k3s ctr -n k8s.io images import -`, piped here so
/// no shell and no temp file is involved. Every bring-up does it: k3s is fresh each time.
pub fn import(image: &str) -> Result<(), String> {
    let mut save = docker_cmd(&["save", image]);
    let mut saving = save.stdout(Stdio::piped()).spawn().map_err(|e| format!("docker save: {e}"))?;
    let imported = load(saving.stdout.take());
    let saved = saving.wait_with_output().map_err(|e| format!("docker save: {e}"))?;
    outcome(&save, saved).and(imported).map(|_| ())
}

/// The importing half, reading the save's stdout as its stdin.
fn load(tar: Option<ChildStdout>) -> Result<String, String> {
    let tar = tar.ok_or("docker save: no stdout")?;
    let mut load = docker_cmd(&["exec", "-i", K3S, "ctr", "-n", "k8s.io", "images", "import", "-"]);
    exec(load.stdin(Stdio::from(tar)))
}

/// `kubectl apply -f -` with the manifest on stdin.
pub fn apply(json: &str) -> Result<(), String> {
    kubectl(&["apply", "-f", "-"], Some(json)).map(|_| ())
}

/// Every FLEET pod in the namespace, as `get pods -o json`. Selected by `simlab.io/part`,
/// so a detached run's Job pod (`part=host`, never Ready once finished) is not counted.
pub fn pods() -> Result<String, String> {
    let selector = format!("{PART_LABEL}={PART}");
    kubectl(&["-n", NAMESPACE, "get", "pods", "-l", &selector, "-o", "json"], None)
}

/// Waiting reasons that will not fix themselves: an image that is not there, a config
/// that cannot be built. Waiting them out would report a timeout for a failure that
/// already said why.
const FATAL: [&str; 5] = [
    "ErrImageNeverPull", "ErrImagePull", "ImagePullBackOff", "CreateContainerConfigError",
    "InvalidImageName",
];
/// A crash loop is fatal from this many restarts: one restart is the startup race the
/// spike saw, two is the binary itself.
const CRASH_RESTARTS: u32 = 2;

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct PodList {
    items: Vec<Pod>,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct Pod {
    metadata: Meta,
    status: PodStatus,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Meta {
    name: String,
    deletion_timestamp: Option<String>,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct PodStatus {
    phase: String,
    conditions: Vec<Condition>,
    container_statuses: Vec<ContainerStatus>,
    init_container_statuses: Vec<ContainerStatus>,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct Condition {
    #[serde(rename = "type")]
    kind: String,
    status: String,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ContainerStatus {
    name: String,
    restart_count: u32,
    state: State,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct State {
    waiting: Option<Waiting>,
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct Waiting {
    reason: String,
}

/// The live pods: a pod being deleted is the previous fleet leaving, not this one.
fn live(json: &str) -> Result<Vec<Pod>, String> {
    let list: PodList = serde_json::from_str(json).map_err(|e| format!("kubectl get pods: {e}"))?;
    Ok(list.items.into_iter().filter(|p| p.metadata.deletion_timestamp.is_none()).collect())
}

fn ready(pod: &Pod) -> bool {
    pod.status.conditions.iter().any(|c| c.kind == "Ready" && c.status == "True")
}

/// Why `pod` has already failed, if it has.
fn fatal(pod: &Pod) -> Option<String> {
    let name = &pod.metadata.name;
    if pod.status.phase == "Failed" {
        return Some(format!("pod {name} failed"));
    }
    let all = pod.status.init_container_statuses.iter().chain(&pod.status.container_statuses);
    all.filter_map(|c| doomed(c).map(|why| format!("pod {name} container {}: {why}", c.name))).next()
}

fn doomed(c: &ContainerStatus) -> Option<String> {
    let reason = c.state.waiting.as_ref()?.reason.as_str();
    let crashing = reason == "CrashLoopBackOff" && c.restart_count >= CRASH_RESTARTS;
    (FATAL.contains(&reason) || crashing).then(|| format!("{reason} ({} restarts)", c.restart_count))
}

/// One look at the fleet: the pods not Ready yet (empty when all `expected` are), or `Err`
/// naming a pod that has already failed. Fewer pods than expected adds a
/// `(k of n pods reported)` entry, so "nothing scheduled yet" is never read as Ready.
pub fn pending(json: &str, expected: usize) -> Result<Vec<String>, String> {
    let pods = live(json)?;
    if let Some(why) = pods.iter().find_map(fatal) {
        return Err(why);
    }
    let mut left: Vec<String> = pods.iter().filter(|p| !ready(p)).map(|p| p.metadata.name.clone()).collect();
    if pods.len() < expected {
        left.push(format!("({} of {expected} pods reported)", pods.len()));
    }
    Ok(left)
}

/// The ordinals of the Ready `devices-<n>` pods, ascending.
pub fn ready_ordinals(json: &str) -> Result<Vec<usize>, String> {
    let pods = live(json)?;
    let ordinal = |p: &Pod| p.metadata.name.strip_prefix("devices-")?.parse::<usize>().ok();
    let mut ords: Vec<usize> = pods.iter().filter(|p| ready(p)).filter_map(ordinal).collect();
    ords.sort_unstable();
    Ok(ords)
}
