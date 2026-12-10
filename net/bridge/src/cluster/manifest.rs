//! The fleet's Kubernetes objects as ONE pure function of the facility (contract section 3),
//! as a JSON `v1 List`: `kubectl apply -f -` takes it, and tests parse it with serde_json.
//!
//! Devices are a StatefulSet of POOLED pods: `devices-<ord>` runs devices `ord*K..ord*K+K`
//! of `devices.json` (the client slices by `POD_NAME`), so every pod spec is identical.
//!
//! `client_seed` is lifted VERBATIM from `run/compose.rs` (since deleted; behaviour-preserving
//! move): the seed derivation is the S-87/S-123 fix, and two copies that drifted would make a
//! cloud fleet fail in a different pattern from the one its compose twin did.

use super::{IMAGE, NAMESPACE, PART, PART_LABEL};
use crate::input::Facility;
use serde_json::{Value, json};
use shared::models::device::lab::LabConfig;

pub const DATABASE_PORT: u16 = 9090;
pub const QUEUE_PORT: u16 = 8000;
pub const QUEUE_NODE_PORT: u16 = 30800;
/// `Never`: an image that was not imported fails loudly as `ErrImageNeverPull`.
pub const PULL_POLICY: &str = "Never";
/// The ConfigMap and the path its `devices.json` is mounted at.
pub const DEVICES_CONFIG: &str = "simlab-devices";
pub const DEVICES_FILE: &str = "/etc/simlab/devices.json";
/// The scheduler annotation on the device set (S-104b's label, Kubernetes-shaped).
pub const SCHEDULER_ANNOTATION: &str = "simlab.io/scheduler";
const LOG_FILTER: &str = "info,tower_http=warn";
pub const WAIT_DEPS: &str = "until curl -sf -o /dev/null http://database:9090/health && curl -sf -o /dev/null http://server:8000/health; do sleep 1; done";

/// Everything the manifest is a function of. Moving to real AWS is `image` (an ECR URI)
/// plus [`PULL_POLICY`]; nothing else here names the laptop.
pub struct Inputs<'a> {
    pub facility: &'a Facility,
    pub lab: &'a LabConfig,
    pub postgres_url: &'a str,
    pub per_pod: usize,
    pub image: &'a str,
}

impl<'a> Inputs<'a> {
    /// The laptop's inputs: the one local image.
    pub fn local(facility: &'a Facility, lab: &'a LabConfig, postgres_url: &'a str, per_pod: usize) -> Self {
        Inputs { facility, lab, postgres_url, per_pod, image: IMAGE }
    }
}

/// One device as `devices.json` carries it. Mirrored by `net/client`, never shared.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DeviceSpec {
    pub id: String,
    pub device_type: String,
    pub operations: Vec<String>,
    pub seed: u64,
}

/// The whole manifest, in apply order.
pub fn manifest(inputs: &Inputs) -> String {
    let items = vec![
        namespace(), secret(inputs.postgres_url), database(inputs.image),
        service("database", DATABASE_PORT, None), server(inputs.image),
        service("server", QUEUE_PORT, Some(QUEUE_NODE_PORT)), config_map(inputs),
        headless("devices"), devices::statefulset(inputs),
    ];
    json!({"apiVersion": "v1", "kind": "List", "items": items}).to_string()
}

/// The devices in lab equipment order, each with its own seed.
pub fn specs(lab: &LabConfig, seed: u64) -> Vec<DeviceSpec> {
    let spec = |e: &shared::models::device::lab::EquipmentEntry| DeviceSpec {
        id: e.id.clone(),
        device_type: e.device_type.clone(),
        operations: e.operations.iter().map(|o| o.as_str().to_string()).collect(),
        seed: client_seed(seed, &e.id),
    };
    lab.equipment.iter().map(spec).collect()
}

/// `devices.json`: [`specs`] as a JSON array.
pub fn devices_json(lab: &LabConfig, seed: u64) -> String {
    serde_json::to_string(&specs(lab, seed)).unwrap_or_else(|_| "[]".to_string())
}

/// Pods for `n` devices at `k` per pod: ceil(n / k).
pub fn replicas(n: usize, k: usize) -> usize {
    n.div_ceil(k.max(1))
}

/// A device's own seed: FNV-1a over its id, xor'd with the run seed — the `seed ^ SALT`
/// convention every independent host stream uses (`crates/workload/src/streams.rs`).
///
/// Deliberately NOT `seed + index`, which is the defect S-87 found in the host: additive
/// seeds make `--seed 7` and `--seed 8` share every device stream but one, so two runs
/// meant to be independent samples are very nearly the same sample. FNV rather than
/// `DefaultHasher` because `DefaultHasher`'s output is explicitly not stable across Rust
/// releases, and a seed that moves when the toolchain moves is not a reproducible run.
pub fn client_seed(seed: u64, device_id: &str) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET;
    for byte in device_id.as_bytes() {
        hash = (hash ^ u64::from(*byte)).wrapping_mul(PRIME);
    }
    seed ^ hash
}

/// `name`/`namespace`/the two labels every object carries.
pub fn meta(name: &str) -> Value {
    json!({"name": name, "namespace": NAMESPACE, "labels": labels(name)})
}

pub fn labels(name: &str) -> Value {
    json!({PART_LABEL: PART, "app": name})
}

fn namespace() -> Value {
    json!({"apiVersion": "v1", "kind": "Namespace", "metadata": {"name": NAMESPACE, "labels": labels(NAMESPACE)}})
}

fn secret(url: &str) -> Value {
    json!({"apiVersion": "v1", "kind": "Secret", "metadata": meta("simlab-db"), "type": "Opaque", "stringData": {"POSTGRES_URL": url}})
}

fn database(image: &str) -> Value {
    let env = vec![
        env("PORT", &DATABASE_PORT.to_string()), env("BACKEND", "postgres"),
        env_from("POSTGRES_URL", json!({"secretKeyRef": {"name": "simlab-db", "key": "POSTGRES_URL"}})),
        env("RUST_LOG", LOG_FILTER),
    ];
    let mut state = container("state", image, &["database"], env, resources(None));
    state["readinessProbe"] = probe_http(DATABASE_PORT);
    deployment("database", state)
}

fn server(image: &str) -> Value {
    let env = vec![
        env("DATABASE_URL", "http://database:9090"), env("PORT", &QUEUE_PORT.to_string()),
        env("RUST_LOG", LOG_FILTER),
    ];
    let mut queue = container("queue", image, &["netserver"], env, resources(None));
    queue["readinessProbe"] = probe_http(QUEUE_PORT);
    deployment("server", queue)
}

fn config_map(inputs: &Inputs) -> Value {
    let devices = devices_json(inputs.lab, inputs.facility.seed);
    json!({"apiVersion": "v1", "kind": "ConfigMap", "metadata": meta(DEVICES_CONFIG),
        "data": {"devices.json": devices, "devices-per-pod": inputs.per_pod.to_string()}})
}

/// One replica of one container, selected by `app`.
pub fn deployment(name: &str, container: Value) -> Value {
    json!({"apiVersion": "apps/v1", "kind": "Deployment", "metadata": meta(name),
        "spec": {"replicas": 1, "selector": {"matchLabels": {"app": name}},
            "template": {"metadata": {"labels": labels(name)},
                "spec": {"containers": [container]}}}})
}

/// A ClusterIP service on `port`, or a NodePort one when `node_port` is given.
pub fn service(name: &str, port: u16, node_port: Option<u16>) -> Value {
    let mut spec = json!({"type": "ClusterIP", "selector": {"app": name}, "ports": [{"port": port, "targetPort": port}]});
    if let Some(node) = node_port {
        (spec["type"], spec["ports"][0]["nodePort"]) = (json!("NodePort"), json!(node));
    }
    json!({"apiVersion": "v1", "kind": "Service", "metadata": meta(name), "spec": spec})
}

fn headless(name: &str) -> Value {
    json!({"apiVersion": "v1", "kind": "Service", "metadata": meta(name), "spec": {"clusterIP": "None", "selector": {"app": name}}})
}

/// A container running `command` on `image`, never pulled.
pub fn container(name: &str, image: &str, command: &[&str], env: Vec<Value>, resources: Value) -> Value {
    json!({"name": name, "image": image, "imagePullPolicy": PULL_POLICY,
        "command": command, "env": env, "resources": resources})
}

pub fn env(name: &str, value: &str) -> Value {
    json!({"name": name, "value": value})
}

/// An env var read from elsewhere (`secretKeyRef`, `fieldRef`, `configMapKeyRef`).
pub fn env_from(name: &str, source: Value) -> Value {
    json!({"name": name, "valueFrom": source})
}

pub fn probe_http(port: u16) -> Value {
    json!({"httpGet": {"path": "/health", "port": port}, "periodSeconds": 2})
}

pub fn probe_exec(command: &[&str], period: u32) -> Value {
    json!({"exec": {"command": command}, "periodSeconds": period})
}

/// 50m/32Mi requested, 128Mi memory limit, plus a CPU limit when given.
pub fn resources(cpu_limit: Option<&str>) -> Value {
    let mut limits = json!({"memory": "128Mi"});
    cpu_limit.into_iter().for_each(|cpu| limits["cpu"] = json!(cpu));
    json!({"requests": {"cpu": "50m", "memory": "32Mi"}, "limits": limits})
}

/// The device StatefulSet, apart because it is most of the manifest.
mod devices {
    use super::*;

    pub fn statefulset(inputs: &Inputs) -> Value {
        let annotations = json!({SCHEDULER_ANNOTATION: inputs.facility.scheduler});
        let mut metadata = meta("devices");
        metadata["annotations"] = annotations.clone();
        let n = replicas(inputs.lab.equipment.len(), inputs.per_pod);
        let pod = json!({"initContainers": [wait_deps(inputs.image)],
            "containers": [client(inputs)], "volumes": [volume()]});
        json!({"apiVersion": "apps/v1", "kind": "StatefulSet", "metadata": metadata,
            "spec": {"serviceName": "devices", "replicas": n, "podManagementPolicy": "Parallel",
                "selector": {"matchLabels": {"app": "devices"}}, "template": {"metadata": {"labels": labels("devices"), "annotations": annotations},
                    "spec": pod}}})
    }

    fn wait_deps(image: &str) -> Value {
        let small = json!({"requests": {"cpu": "10m", "memory": "8Mi"}, "limits": {"memory": "32Mi"}});
        container("wait-deps", image, &["sh", "-c", WAIT_DEPS], Vec::new(), small)
    }

    fn client(inputs: &Inputs) -> Value {
        let mut client = container("client", inputs.image, &["client"], env(inputs.facility), resources(Some("500m")));
        client["readinessProbe"] = probe_exec(&["client", "--probe"], 3);
        let mut live = probe_exec(&["client", "--probe"], 5);
        live["initialDelaySeconds"] = json!(20);
        live["failureThreshold"] = json!(3);
        client["livenessProbe"] = live;
        client["volumeMounts"] = json!([{"name": "devices", "mountPath": "/etc/simlab", "readOnly": true}]);
        client
    }

    fn volume() -> Value {
        json!({"name": "devices", "configMap": {"name": DEVICES_CONFIG, "items": [{"key": "devices.json", "path": "devices.json"}]}})
    }

    /// Same keys and the same `to_string` as the deleted `run/compose.rs`'s `facility_env`,
    /// less `TRANSPORT_TYPE`: HTTP polling is the only transport the images still carry.
    fn env(f: &Facility) -> Vec<Value> {
        vec![
            env_from("POD_NAME", json!({"fieldRef": {"fieldPath": "metadata.name"}})),
            super::env("DEVICES_FILE", DEVICES_FILE),
            env_from("DEVICES_PER_POD", json!({"configMapKeyRef": {"name": DEVICES_CONFIG, "key": "devices-per-pod"}})),
            super::env("TIME_FACTOR", &f.time_factor.to_string()), super::env("FAIL_RATE", &f.fail_rate.to_string()),
            super::env("DOWNTIME", &f.downtime.to_string()),
            super::env("POLL_INTERVAL_MS", &f.poll_interval_ms.to_string()),
            super::env("DATABASE_URL", "http://database:9090"), super::env("SERVER_URL", "http://server:8000"),
            super::env("RUST_LOG", "info"),
        ]
    }
}
