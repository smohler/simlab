//! Contract sections 1 and 2 of the fleet move: the `devices.json` wire shape, the pod's slice
//! of it, the env that selects POOL or SINGLE mode, the probe's staleness rule and the
//! registration retry. All pure: `from_vars` takes the env as a closure, so nothing here
//! touches the process environment, the network or the clock.

use super::*;
use crate::probe::{STALE_AFTER, stale};
use crate::registry::{advertised, backoff, retry_until_ok};
use crate::validator::DeviceValidator;
use shared::models::operation::Operation;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

/// The literal the bridge's manifest test pins too. Both sides mirror the struct; this string
/// is the only thing that couples them.
const DEVICES_JSON: &str = r#"[{"id":"sim-device-1","device_type":"Storage","operations":["wait"],"seed":10928826763825130357},{"id":"sim-device-2","device_type":"Single/Long","operations":["read","incubate"],"seed":10928827863336758584}]"#;

fn spec(n: usize) -> DeviceSpec {
    DeviceSpec {
        id: format!("sim-device-{n}"),
        device_type: "Storage".into(),
        operations: vec!["wait".into()],
        seed: n as u64,
    }
}

fn specs(n: usize) -> Vec<DeviceSpec> {
    (1..=n).map(spec).collect()
}

fn ids(slice: &[DeviceSpec]) -> Vec<String> {
    slice.iter().map(|d| d.id.clone()).collect()
}

/// An env lookup over a literal table, with DEVICES_FILE pointing at `DEVICES_JSON`.
fn resolve(pairs: &[(&str, &str)]) -> Result<Vec<Device>, String> {
    let env: HashMap<String, String> =
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    from_vars(|key| env.get(key).cloned(), |_| Ok(DEVICES_JSON.to_string()))
}

const POOLED: [(&str, &str); 3] = [
    ("DEVICES_FILE", "/etc/simlab/devices.json"),
    ("POD_NAME", "devices-0"),
    ("DEVICES_PER_POD", "5"),
];

#[test]
fn the_wire_literal_parses_field_for_field_and_ignores_unknown_fields() {
    let parsed = parse(DEVICES_JSON).expect("the contract literal");
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0], DeviceSpec {
        id: "sim-device-1".into(),
        device_type: "Storage".into(),
        operations: vec!["wait".into()],
        seed: 10928826763825130357,
    });
    assert_eq!(parsed[1], DeviceSpec {
        id: "sim-device-2".into(),
        device_type: "Single/Long".into(),
        operations: vec!["read".into(), "incubate".into()],
        seed: 10928827863336758584,
    });
    let extra = r#"[{"id":"a","device_type":"t","operations":[],"seed":1,"bench":3}]"#;
    assert_eq!(parse(extra).expect("an added field must not break an old client").len(), 1);
}

#[test]
fn the_ordinal_is_the_text_after_the_last_dash() {
    assert_eq!(ordinal("devices-0"), Ok(0));
    assert_eq!(ordinal("devices-12"), Ok(12));
    assert!(ordinal("devices").is_err());
    assert!(ordinal("devices-x").is_err());
}

#[test]
fn each_pod_takes_k_consecutive_devices_and_a_pod_past_the_end_is_an_error() {
    let ten = specs(10);
    assert_eq!(ids(&slice(&ten, 0, 5).unwrap()), ids(&ten[0..5]));
    assert_eq!(ids(&slice(&ten, 1, 5).unwrap()), ids(&ten[5..10]));
    let past = slice(&ten, 2, 5).expect_err("ordinal 2 of 2 pods");
    assert!(past.contains("N=10") && past.contains("K=5") && past.contains('2'), "{past}");
    assert_eq!(ids(&slice(&specs(7), 1, 5).unwrap()), ["sim-device-6", "sim-device-7"]);
    assert!(slice(&ten, 0, 0).is_err(), "K=0 owns nothing");
}

/// The StatefulSet runs `ceil(N/K)` pods; between them every device runs exactly once.
#[test]
fn the_slices_partition_the_devices_in_order() {
    for n in 1..=23 {
        let all = specs(n);
        for k in 1..=6 {
            let union: Vec<String> =
                (0..n.div_ceil(k)).flat_map(|ord| ids(&slice(&all, ord, k).unwrap())).collect();
            assert_eq!(union, ids(&all), "N={n} K={k}");
            assert!(slice(&all, n.div_ceil(k), k).is_err(), "N={n} K={k}: a spare pod");
        }
    }
}

#[test]
fn pool_mode_names_the_variable_it_is_missing() {
    let without = |key: &str| POOLED.iter().copied().filter(|(k, _)| *k != key).collect::<Vec<_>>();
    for key in ["POD_NAME", "DEVICES_PER_POD"] {
        let err = resolve(&without(key)).expect_err(key);
        assert!(err.contains(key), "{err}");
    }
    let zero = [POOLED[0], POOLED[1], ("DEVICES_PER_POD", "0")];
    assert!(resolve(&zero).expect_err("K=0").contains("DEVICES_PER_POD"));
    let unreadable = from_vars(|k| (k == "DEVICES_FILE").then(|| "/nope".into()), |_| Err("gone".into()));
    assert!(unreadable.is_err());
}

#[test]
fn single_mode_keeps_todays_env_and_pool_mode_gives_each_device_its_own_heartbeat() {
    let single = resolve(&[]).expect("no env at all is a valid single device");
    assert_eq!(single, [Device {
        id: "unknown".into(),
        device_type: "generic_device".into(),
        operations: None,
        seed: None,
        heartbeat: "/tmp/heartbeat".into(),
    }]);
    let set = resolve(&[("DEVICE_OPERATIONS", " Wait, ,READ "), ("SEED", "7")]).unwrap();
    assert_eq!(set[0].operations, Some(vec!["wait".into(), "read".into()]));
    assert_eq!(set[0].seed, Some(7));

    let pooled = resolve(&POOLED).expect("a valid pool");
    let beats: Vec<_> = pooled.iter().map(|d| d.heartbeat.clone()).collect();
    assert_eq!(beats, [PathBuf::from("/tmp/heartbeat-sim-device-1"), "/tmp/heartbeat-sim-device-2".into()]);
    assert_eq!(pooled[1].seed, Some(10928827863336758584));
}

#[test]
fn a_missing_or_old_heartbeat_is_stale_and_a_fresh_one_is_not() {
    let devices = resolve(&POOLED).unwrap();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let at = |ages: [Option<u64>; 2]| {
        move |p: &Path| {
            let i = devices_index(p);
            ages[i].map(|age| now - Duration::from_secs(age))
        }
    };
    assert!(stale(&devices, at([Some(0), Some(11)]), now).is_empty());
    assert_eq!(stale(&devices, at([Some(1), Some(13)]), now), ["sim-device-2"]);
    assert_eq!(stale(&devices, at([None, Some(1)]), now), ["sim-device-1"]);
    assert_eq!(STALE_AFTER, Duration::from_secs(12));
}

fn devices_index(path: &Path) -> usize {
    usize::from(path.to_string_lossy().ends_with("-2"))
}

#[test]
fn the_backoff_doubles_from_250_ms_and_caps_at_5_s() {
    let ms: Vec<u128> = (0..7).map(|n| backoff(n).as_millis()).collect();
    assert_eq!(ms, [250, 500, 1000, 2000, 4000, 5000, 5000]);
    assert_eq!(backoff(u32::MAX), Duration::from_secs(5), "no overflow at the far end");
}

#[tokio::test(start_paused = true)]
async fn registration_is_retried_until_it_succeeds() {
    let calls = Cell::new(0);
    let start = tokio::time::Instant::now();
    let attempts = retry_until_ok(
        |n| {
            calls.set(calls.get() + 1);
            async move { if n < 2 { Err("down") } else { Ok(()) } }
        },
        tokio::time::sleep,
    )
    .await;
    assert_eq!((attempts, calls.get()), (3, 3));
    assert_eq!(start.elapsed(), Duration::from_millis(750), "slept backoff(0) + backoff(1)");
}

/// SINGLE mode's asymmetry: an unset list advertises transfer,seal yet accepts everything.
#[test]
fn an_unset_operation_list_advertises_the_default_pair_and_accepts_all() {
    let mut device = resolve(&[]).unwrap().remove(0);
    assert_eq!(advertised(&device), [Operation::Transfer, Operation::Seal]);
    assert!(DeviceValidator::new(device.id.clone(), None).can_execute("read"));
    device.operations = Some(vec!["wait".into()]);
    assert_eq!(advertised(&device), [Operation::Wait]);
    let gated = DeviceValidator::new(device.id.clone(), device.operations.as_deref());
    assert!(gated.can_execute("wait"));
    assert!(!gated.can_execute("read"));
}

/// One process, every device at once: three one-second sessions take one second, not three.
#[tokio::test(start_paused = true)]
async fn every_pooled_device_runs_concurrently() {
    let done = Rc::new(RefCell::new(Vec::new()));
    let start = tokio::time::Instant::now();
    let devices = resolve(&POOLED).unwrap();
    run_all(devices, |device| {
        let done = done.clone();
        async move {
            tokio::time::sleep(Duration::from_secs(1)).await;
            done.borrow_mut().push(device.id);
        }
    })
    .await;
    assert_eq!(done.borrow().len(), 2);
    assert_eq!(start.elapsed(), Duration::from_secs(1));
}
