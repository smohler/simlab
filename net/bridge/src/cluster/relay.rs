//! The queue back on `127.0.0.1:8000`, where the host has always looked for it.
//!
//! The server Service is a NodePort (30800) on the k3s node, which is a container on a
//! docker network — and the Docker Desktop VM does not route the Mac to container IPs.
//! A `kubectl port-forward` launched through `docker exec` would bind INSIDE k3s, so it
//! would not help either. What does: a socat container on k3s's own network, publishing
//! 8000 on the Mac's loopback and forwarding to `<k3s ip>:30800`.
//!
//! It is a NAMED container rather than a child process, so there is nothing to orphan,
//! and the NodePort is stable across pod restarts, so the relay survives them.

use super::manifest::{QUEUE_NODE_PORT, QUEUE_PORT};
use super::{IMAGE, K3S, RELAY, docker_cmd, exec, remove, until};
use std::collections::BTreeMap;
use std::time::Duration;

/// How long the relay gets to answer `/health` through to the queue.
pub const RELAY_TIMEOUT: Duration = Duration::from_secs(15);

/// (Re)start the relay and wait until the queue answers through it.
pub fn start() -> Result<(), String> {
    let (network, ip) = route()?;
    stop()?;
    launch(&network, &ip)?;
    let health = format!("http://127.0.0.1:{QUEUE_PORT}/health");
    let probe = || exec(&mut docker_cmd(&["exec", RELAY, "curl", "-sf", &health])).map(|_| true);
    until(RELAY_TIMEOUT, "queue relay", probe)
}

/// k3s's network and address, as [`target`] picks them.
fn route() -> Result<(String, String), String> {
    target(&exec(&mut docker_cmd(&["inspect", K3S, "--format", "{{json .NetworkSettings.Networks}}"]))?)
}

/// The contract's `docker run`: socat on `network`, 8000 on the Mac's loopback, forwarding
/// to the NodePort on `ip`.
fn launch(network: &str, ip: &str) -> Result<String, String> {
    let publish = format!("127.0.0.1:{QUEUE_PORT}:{QUEUE_PORT}");
    let listen = format!("TCP-LISTEN:{QUEUE_PORT},fork,reuseaddr");
    let to = format!("TCP:{ip}:{QUEUE_NODE_PORT}");
    exec(&mut docker_cmd(&[
        "run", "-d", "--name", RELAY, "--network", network, "-p", &publish,
        "--entrypoint", "socat", IMAGE, &listen, &to,
    ]))
}

/// Remove the relay; an absent one is already stopped.
pub fn stop() -> Result<(), String> {
    remove(RELAY)
}

#[derive(serde::Deserialize)]
struct Network {
    #[serde(rename = "IPAddress", default)]
    ip: String,
}

/// Which network to join and which address to forward to, from k3s's
/// `.NetworkSettings.Networks`: `bridge` when it has an address, else the first network
/// by name that does.
pub fn target(json: &str) -> Result<(String, String), String> {
    let networks: BTreeMap<String, Network> =
        serde_json::from_str(json).map_err(|e| format!("{K3S} networks: {e}"))?;
    let addressed = |(_, n): &(&String, &Network)| !n.ip.is_empty();
    let bridge = networks.iter().filter(addressed).find(|(name, _)| *name == "bridge");
    let chosen = bridge.or_else(|| networks.iter().find(addressed));
    let (name, net) = chosen.ok_or_else(|| format!("{K3S} has no network with an IP address: {json}"))?;
    Ok((name.clone(), net.ip.clone()))
}
