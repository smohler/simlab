//! Which devices this process runs: one from the environment (SINGLE mode, one device per process),
//! or a slice of `devices.json` chosen by the pod's StatefulSet ordinal (POOL mode, the
//! Kubernetes fleet). `DEVICES_FILE` is the switch.
//!
//! `DeviceSpec` mirrors the bridge's `cluster::manifest::DeviceSpec` field for field. There is
//! no shared type on purpose — the two sides meet only at the JSON, the same boundary style as
//! the host and `netbridge` — so each side pins the same literal in a test instead.
//!
//! The env reads are behind `from_vars`, which takes the lookup and the file reader as
//! arguments: the tests need no process environment and so no lock.

use crate::heartbeat::HEARTBEAT_PATH;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// One entry of `devices.json`. Unknown fields are ignored (no `deny_unknown_fields`), so the
/// bridge can add one without breaking a client built before it.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct DeviceSpec {
    pub(crate) id: String,
    pub(crate) device_type: String,
    pub(crate) operations: Vec<String>,
    pub(crate) seed: u64,
}

/// What one device session runs with. `operations` and `seed` are optional because SINGLE mode
/// keeps today's asymmetry: an unset `DEVICE_OPERATIONS` advertises transfer,seal at
/// registration while the validator accepts everything, and an unset `SEED` means entropy.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Device {
    pub(crate) id: String,
    pub(crate) device_type: String,
    pub(crate) operations: Option<Vec<String>>,
    pub(crate) seed: Option<u64>,
    pub(crate) heartbeat: PathBuf,
}

impl Device {
    /// A pooled device writes its own heartbeat file, since K of them share one `/tmp`.
    fn pooled(spec: DeviceSpec) -> Self {
        Self {
            heartbeat: PathBuf::from(format!("{HEARTBEAT_PATH}-{}", spec.id)),
            id: spec.id,
            device_type: spec.device_type,
            operations: Some(spec.operations),
            seed: Some(spec.seed),
        }
    }
}

/// The StatefulSet ordinal: the text after the LAST '-' of the pod name (`devices-12` -> 12).
pub(crate) fn ordinal(pod: &str) -> Result<usize, String> {
    pod.rsplit_once('-')
        .and_then(|(_, ord)| ord.parse().ok())
        .ok_or_else(|| format!("POD_NAME '{pod}' does not end in -<ordinal>"))
}

/// `devices[ord*K .. min(ord*K+K, N)]`. Empty is an error, not an idle pod: a pod past the
/// end means the replica count and K disagree, and that has to be loud.
pub(crate) fn slice(all: &[DeviceSpec], ord: usize, per_pod: usize) -> Result<Vec<DeviceSpec>, String> {
    let n = all.len();
    let start = ord.saturating_mul(per_pod);
    let end = start.saturating_add(per_pod).min(n);
    if per_pod == 0 || start >= end {
        return Err(format!("pod ordinal {ord} owns no devices (N={n}, K={per_pod})"));
    }
    Ok(all[start..end].to_vec())
}

/// The devices this process runs, from the real environment and filesystem.
pub(crate) fn from_env() -> Result<Vec<Device>, String> {
    from_vars(|key| std::env::var(key).ok(), |path| {
        std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read DEVICES_FILE {}: {e}", path.display()))
    })
}

/// The pure decision behind `from_env`.
pub(crate) fn from_vars(
    get: impl Fn(&str) -> Option<String>,
    read_file: impl Fn(&Path) -> Result<String, String>,
) -> Result<Vec<Device>, String> {
    let Some(file) = get("DEVICES_FILE") else {
        return Ok(vec![single(&get)]);
    };
    let ord = ordinal(&required(&get, "POD_NAME")?)?;
    let per_pod = positive(&required(&get, "DEVICES_PER_POD")?)?;
    let all = parse(&read_file(Path::new(&file))?)?;
    Ok(slice(&all, ord, per_pod)?.into_iter().map(Device::pooled).collect())
}

fn required(get: &impl Fn(&str) -> Option<String>, key: &str) -> Result<String, String> {
    get(key).ok_or_else(|| format!("{key} is required when DEVICES_FILE is set"))
}

fn positive(text: &str) -> Result<usize, String> {
    match text.trim().parse::<usize>() {
        Ok(k) if k > 0 => Ok(k),
        _ => Err(format!("DEVICES_PER_POD must be a positive integer, got '{text}'")),
    }
}

pub(crate) fn parse(text: &str) -> Result<Vec<DeviceSpec>, String> {
    serde_json::from_str(text).map_err(|e| format!("DEVICES_FILE is not a device list: {e}"))
}

/// Today's one-device-per-process configuration, read exactly as before.
fn single(get: &impl Fn(&str) -> Option<String>) -> Device {
    Device {
        id: get("CLIENT_ID").unwrap_or_else(|| "unknown".to_string()),
        device_type: get("DEVICE_TYPE").unwrap_or_else(|| "generic_device".to_string()),
        operations: get("DEVICE_OPERATIONS").map(|ops| operations(&ops)),
        seed: get("SEED").and_then(|s| s.parse().ok()),
        heartbeat: PathBuf::from(HEARTBEAT_PATH),
    }
}

/// `DEVICE_OPERATIONS` as a list: split on ',', trimmed, lowercased, empties dropped.
fn operations(text: &str) -> Vec<String> {
    text.split(',')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Run every device of this process concurrently and wait for all of them. A `LocalSet`
/// rather than `tokio::spawn`: a session holds `BoxError` (`Box<dyn Error>`, not `Send`)
/// across awaits, so its future is `!Send`.
pub(crate) async fn run_all<F, Fut>(devices: Vec<Device>, run: F)
where
    F: Fn(Device) -> Fut,
    Fut: Future<Output = ()> + 'static,
{
    let local = tokio::task::LocalSet::new();
    let running: Vec<_> = devices.into_iter().map(|d| local.spawn_local(run(d))).collect();
    local
        .run_until(async move {
            for device in running {
                let _ = device.await;
            }
        })
        .await;
}

#[cfg(test)]
#[path = "pool_test.rs"]
mod pool_test;
