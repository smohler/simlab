//! What the running fleet's devices are, and how many are serving (`--devices`, `--status`).
//!
//! Read from the cluster, never from Postgres: a `capabilities` row outlives the device
//! that wrote it. The ConfigMap says which device each pod ordinal hosts (the same slice
//! rule the client applies to itself), and a device counts only when its POD is Ready —
//! which the client's `--probe` makes mean "every device in this pod registered and is
//! heartbeating", not merely "the process exists".
//!
//! `containers_up` in the record therefore counts DEVICES now. The field keeps its name
//! because it is the wire contract with the host.

use super::kubectl::{self, k3s_running, ready_ordinals};
use super::manifest::{DEVICES_CONFIG, DeviceSpec};
use super::{NAMESPACE, per_pod_from};

/// One serving instrument, in the row shape `run/devices.rs` reported.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Registered {
    pub device: String,
    pub device_type: String,
    pub operations: Vec<String>,
}

/// How many devices are Ready; 0 when k3s is not even running.
pub fn devices_up() -> Result<usize, String> {
    match k3s_running() {
        true => rows().map(|r| r.len()),
        false => Ok(0),
    }
}

/// The serving devices as JSON, for `--devices`.
pub fn read() -> Result<String, String> {
    if !k3s_running() {
        return Err("no fleet is up".to_string());
    }
    serde_json::to_string(&rows()?).map_err(|e| format!("device census: {e}"))
}

fn rows() -> Result<Vec<Registered>, String> {
    let (devices, k) = devices_config()?;
    Ok(census(&devices, k, &ready_pods()?))
}

fn devices_config() -> Result<(Vec<DeviceSpec>, usize), String> {
    config(&kubectl::kubectl(&["-n", NAMESPACE, "get", "configmap", DEVICES_CONFIG, "-o", "json"], None)?)
}

fn ready_pods() -> Result<Vec<usize>, String> {
    ready_ordinals(&kubectl::kubectl(&["-n", NAMESPACE, "get", "pods", "-l", "app=devices", "-o", "json"], None)?)
}

/// The device list and K out of the `simlab-devices` ConfigMap's JSON.
pub fn config(json: &str) -> Result<(Vec<DeviceSpec>, usize), String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("{DEVICES_CONFIG}: {e}"))?;
    let text = v.pointer("/data/devices.json").and_then(|d| d.as_str());
    let text = text.ok_or_else(|| format!("{DEVICES_CONFIG}: no devices.json"))?;
    let devices = serde_json::from_str(text).map_err(|e| format!("{DEVICES_CONFIG} devices.json: {e}"))?;
    let k = per_pod_from(v.pointer("/data/devices-per-pod").and_then(|k| k.as_str()));
    Ok((devices, k))
}

/// The devices whose pod (`index / k`) is among `ready`, in device order.
pub fn census(devices: &[DeviceSpec], k: usize, ready: &[usize]) -> Vec<Registered> {
    let k = k.max(1);
    let serving = devices.iter().enumerate().filter(|(i, _)| ready.contains(&(i / k)));
    let row = |(_, d): (usize, &DeviceSpec)| Registered {
        device: d.id.clone(),
        device_type: d.device_type.clone(),
        operations: d.operations.clone(),
    };
    serving.map(row).collect()
}
