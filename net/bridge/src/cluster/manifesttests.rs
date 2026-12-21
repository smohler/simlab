//! The manifest contract (fleet-move contract section 3), pinned by parsing what
//! [`manifest::manifest`] writes. Pure: no cluster, no docker.

use super::manifest::{self, DeviceSpec, Inputs, client_seed, replicas, specs};
use crate::input::Facility;
use crate::lab;
use serde_json::Value;
use shared::models::device::lab::{EquipmentEntry, LabConfig};
use shared::models::operation::Operation;

/// The literal both sides of `devices.json` pin (contract section 1).
const CONTRACT: &str = r#"[{"id":"sim-device-1","device_type":"Storage","operations":["wait"],"seed":10928826763825130357},{"id":"sim-device-2","device_type":"Single/Long","operations":["read","incubate"],"seed":10928827863336758584}]"#;

fn facility() -> Facility {
    Facility {
        bpa_num: 2,
        ipb_num: 5,
        dist_balance: 0.5,
        storage_capacity: 8,
        fail_rate: 0.05,
        downtime: 60.0,
        sim_duration: 480.0,
        seed: 42,
        time_factor: 20.0,
        time_budget_secs: 60,
        node_type_ratios: [0.2, 0.2, 0.2, 0.2, 0.2, 0.0],
        class_mix: crate::input::default_class_mix(),
        poll_interval_ms: 100,
        scheduler: "edf".to_string(),
    }
}

fn items(f: &Facility) -> Vec<Value> {
    let lab = lab::build(f).expect("a 2x5 lab");
    let inputs = Inputs::local(f, &lab, "postgres://simlab:simlab-local@10.0.0.9:7001/simlab", 5);
    let list: Value = serde_json::from_str(&manifest::manifest(&inputs)).expect("JSON");
    assert_eq!((list["apiVersion"].as_str(), list["kind"].as_str()), (Some("v1"), Some("List")));
    list["items"].as_array().expect("items").clone()
}

fn find<'a>(items: &'a [Value], kind: &str, name: &str) -> &'a Value {
    let hit = items.iter().find(|i| i["kind"] == kind && i["metadata"]["name"] == name);
    hit.unwrap_or_else(|| panic!("no {kind} {name}"))
}

/// Every container of every pod template, init containers included.
fn containers(items: &[Value]) -> Vec<&Value> {
    let specs = items.iter().filter_map(|i| i.pointer("/spec/template/spec"));
    specs.flat_map(|s| {
        let init = s["initContainers"].as_array().into_iter().flatten();
        init.chain(s["containers"].as_array().into_iter().flatten())
    }).collect()
}

fn client(items: &[Value]) -> &Value {
    &find(items, "StatefulSet", "devices")["spec"]["template"]["spec"]["containers"][0]
}

fn env<'a>(container: &'a Value, name: &str) -> &'a Value {
    let all = container["env"].as_array().expect("env");
    all.iter().find(|e| e["name"] == name).unwrap_or_else(|| panic!("no env {name}"))
}

/// (a) The items, in apply order, with the two service shapes that matter.
#[test]
fn a_2x5_facility_is_nine_objects_in_apply_order() {
    let items = items(&facility());
    let shape: Vec<(String, String)> = items.iter().map(|i| {
        (i["kind"].as_str().unwrap().to_string(), i["metadata"]["name"].as_str().unwrap().to_string())
    }).collect();
    let want = [("Namespace", "simlab"), ("Secret", "simlab-db"), ("Deployment", "database"),
        ("Service", "database"), ("Deployment", "server"), ("Service", "server"),
        ("ConfigMap", "simlab-devices"), ("Service", "devices"), ("StatefulSet", "devices")];
    let want: Vec<(String, String)> = want.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect();
    assert_eq!(shape, want);
    let server = &find(&items, "Service", "server")["spec"];
    assert_eq!(server["type"], "NodePort");
    assert_eq!((server["ports"][0]["port"].as_u64(), server["ports"][0]["nodePort"].as_u64()), (Some(8000), Some(30800)));
    assert_eq!(find(&items, "Service", "devices")["spec"]["clusterIP"], "None");
    assert_eq!(find(&items, "StatefulSet", "devices")["spec"]["replicas"], 2);
    for item in &items {
        assert_eq!(item["metadata"]["labels"]["simlab.io/part"], "fleet", "{}", item["metadata"]);
    }
}

/// (b) Pods are ceil(N/K), and the client's slice rule gives every pod devices and
/// misses none.
#[test]
fn replicas_is_ceil_and_every_pod_slice_is_nonempty_and_covering() {
    assert_eq!((replicas(10, 5), replicas(11, 5), replicas(1, 5)), (2, 3, 1));
    for n in 1..=23 {
        for k in 1..=7 {
            let pods = replicas(n, k);
            let mut covered = 0;
            for ord in 0..pods {
                let slice = (ord * k)..(ord * k + k).min(n);
                assert!(!slice.is_empty(), "n={n} k={k} pod {ord}");
                covered += slice.len();
            }
            assert_eq!(covered, n, "n={n} k={k}");
        }
    }
}

/// (c) `devices.json` is the lab, in lab order, with each device's own seed.
#[test]
fn devices_json_is_the_lab_in_order_with_distinct_per_device_seeds() {
    let f = facility();
    let lab = lab::build(&f).expect("lab");
    let devices = specs(&lab, f.seed);
    assert_eq!(devices.len(), 10);
    for (i, (d, e)) in devices.iter().zip(&lab.equipment).enumerate() {
        assert_eq!(d.id, format!("sim-device-{}", i + 1));
        assert_eq!(d.device_type, e.device_type);
        assert_eq!(d.operations, e.operations.iter().map(|o| o.as_str()).collect::<Vec<_>>());
        assert_eq!(d.seed, client_seed(f.seed, &d.id));
    }
    let mut seeds: Vec<u64> = devices.iter().map(|d| d.seed).collect();
    seeds.sort_unstable();
    seeds.dedup();
    assert_eq!(seeds.len(), 10, "every device fails on its own stream");
    let carried = find(&items(&f), "ConfigMap", "simlab-devices")["data"].clone();
    assert_eq!(carried["devices.json"], manifest::devices_json(&lab, f.seed));
    assert_eq!(carried["devices-per-pod"], "5");
}

/// (c) The contract literal, both ways: it deserializes into this side's mirror, and a
/// two-device lab at seed 42 serializes to it byte for byte.
#[test]
fn the_contract_literal_round_trips_through_device_spec() {
    let parsed: Vec<DeviceSpec> = serde_json::from_str(CONTRACT).expect("the literal parses");
    assert_eq!(parsed[1].operations, ["read", "incubate"]);
    let lab = LabConfig::new("x".to_string(), vec![
        EquipmentEntry::new("sim-device-1".to_string(), "Storage".to_string(), vec![Operation::Wait]),
        EquipmentEntry::new("sim-device-2".to_string(), "Single/Long".to_string(), vec![Operation::Read, Operation::Incubate]),
    ]);
    assert_eq!(manifest::devices_json(&lab, 42), CONTRACT);
}

/// (d) One image, never pulled, and each workload names its own binary.
#[test]
fn every_container_is_the_local_image_never_pulled_with_its_own_command() {
    let items = items(&facility());
    for c in containers(&items) {
        assert_eq!((c["image"].as_str(), c["imagePullPolicy"].as_str()), (Some("simlab-fleet:local"), Some("Never")), "{c}");
    }
    let command = |kind, name| find(&items, kind, name)["spec"]["template"]["spec"]["containers"][0]["command"].clone();
    assert_eq!(command("Deployment", "database"), serde_json::json!(["database"]));
    assert_eq!(command("Deployment", "server"), serde_json::json!(["netserver"]));
    assert_eq!(command("StatefulSet", "devices"), serde_json::json!(["client"]));
}

/// (e) The facility's clock and failure knobs reach the devices exactly as compose wrote
/// them, and each pod finds its own slice.
#[test]
fn device_env_carries_the_facility_and_the_pod_identity() {
    let f = facility();
    let items = items(&f);
    let c = client(&items);
    assert_eq!(env(c, "TIME_FACTOR")["value"], f.time_factor.to_string());
    assert_eq!(env(c, "FAIL_RATE")["value"], f.fail_rate.to_string());
    assert_eq!(env(c, "DOWNTIME")["value"], f.downtime.to_string());
    assert_eq!(env(c, "POLL_INTERVAL_MS")["value"], f.poll_interval_ms.to_string());
    assert_eq!(env(c, "POD_NAME")["valueFrom"]["fieldRef"]["fieldPath"], "metadata.name");
    let per_pod = &env(c, "DEVICES_PER_POD")["valueFrom"]["configMapKeyRef"];
    assert_eq!((per_pod["name"].as_str(), per_pod["key"].as_str()), (Some("simlab-devices"), Some("devices-per-pod")));
    assert_eq!(env(c, "DEVICES_FILE")["value"], "/etc/simlab/devices.json");
}

/// (f) S-176's filter: the request layer quiet on the two services, devices at plain info.
#[test]
fn rust_log_filters_the_request_layer_on_state_and_queue_only() {
    let items = items(&facility());
    let first = |name| find(&items, "Deployment", name)["spec"]["template"]["spec"]["containers"][0].clone();
    assert_eq!(env(&first("database"), "RUST_LOG")["value"], "info,tower_http=warn");
    assert_eq!(env(&first("server"), "RUST_LOG")["value"], "info,tower_http=warn");
    assert_eq!(env(client(&items), "RUST_LOG")["value"], "info");
}

/// (g) The database URL carries a password, so it lives in the Secret alone.
#[test]
fn postgres_url_is_only_in_the_secret_and_referenced_by_key() {
    let items = items(&facility());
    let url = "postgres://simlab:simlab-local@10.0.0.9:7001/simlab";
    assert_eq!(find(&items, "Secret", "simlab-db")["stringData"]["POSTGRES_URL"], url);
    for c in containers(&items) {
        assert!(!c.to_string().contains(url), "a literal POSTGRES_URL in {c}");
    }
    let state = &find(&items, "Deployment", "database")["spec"]["template"]["spec"]["containers"][0];
    assert_eq!(env(state, "POSTGRES_URL")["valueFrom"]["secretKeyRef"]["name"], "simlab-db");
}

/// (h) The running set says which policy it was built for, on the set and on each pod.
#[test]
fn the_scheduler_annotation_is_the_facilitys_scheduler() {
    let items = items(&facility());
    let set = find(&items, "StatefulSet", "devices");
    assert_eq!(set["metadata"]["annotations"]["simlab.io/scheduler"], "edf");
    assert_eq!(set["spec"]["template"]["metadata"]["annotations"]["simlab.io/scheduler"], "edf");
}

/// (i) Ready and alive both mean what `client --probe` says: every device heartbeating.
#[test]
fn readiness_and_liveness_are_the_clients_own_probe() {
    let items = items(&facility());
    let c = client(&items);
    let probe = serde_json::json!(["client", "--probe"]);
    assert_eq!(c["readinessProbe"]["exec"]["command"], probe);
    assert_eq!(c["livenessProbe"]["exec"]["command"], probe);
    assert_eq!(c["livenessProbe"]["initialDelaySeconds"], 20);
}

/// Written, and legitimately read by no Rust here: `EnvFilter::try_from_default_env()` names
/// `RUST_LOG` inside tracing-subscriber. A key belongs here only with its reader named.
const FOREIGN: [&str; 1] = ["RUST_LOG"];

/// Every `.rs` under `net/` outside this module, which would otherwise read its own keys.
fn rust_under_net(dir: &std::path::Path, found: &mut Vec<String>) {
    let skip = |p: &std::path::Path| p.ends_with("bridge/src/cluster") || p.ends_with("target");
    for path in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
        match (path.is_dir(), path.extension().is_some_and(|e| e == "rs")) {
            (true, _) if !skip(&path) => rust_under_net(&path, found),
            (false, true) => found.push(std::fs::read_to_string(&path).unwrap_or_default()),
            _ => {}
        }
    }
}

/// S-125 (was `tests/it/cloud/envkeys.rs`, which scanned the compose generator): an env key
/// a container is handed and nothing reads is a knob that lies. Every key the manifest writes
/// must appear as a `"KEY"` literal in some Rust under `net/` — a `const X_ENV: &str = "KEY"`
/// counts, which is the deliberate over-approximation the old audit made.
#[test]
fn every_env_key_the_manifest_writes_is_read_by_rust_under_net() {
    let net = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut sources = Vec::new();
    rust_under_net(&net, &mut sources);
    assert!(sources.len() > 50, "the scan found {} files under net/", sources.len());
    let items = items(&facility());
    let all = containers(&items).into_iter();
    let env = all.flat_map(|c| c["env"].as_array().cloned().unwrap_or_default());
    let written: Vec<String> = env.filter_map(|e| e["name"].as_str().map(str::to_string)).collect();
    assert!(written.len() >= 15, "the manifest wrote only {written:?}");
    for key in written {
        let read = sources.iter().any(|s| s.contains(&format!("\"{key}\"")));
        let foreign = FOREIGN.contains(&key.as_str());
        assert!(read || foreign, "{key} is written by the manifest and read by nothing");
    }
}
