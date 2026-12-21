use super::*;
use input::{DEMAND_FILE, FACILITY_FILE};
use std::path::{Path, PathBuf};

const SPEC: &str = r#"{"bpa_num":1,"ipb_num":1,"dist_balance":0.5,"storage_capacity":4,
    "fail_rate":0.0,"downtime":0.0,"sim_duration":480.0,"seed":7,"time_factor":2.0,
    "time_budget_secs":60,"node_type_ratios":[0.2,0.2,0.2,0.2,0.2]}"#;

fn argv(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| s.to_string()).collect()
}

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bridge-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("fixture");
    path
}

/// The boundary is line-oriented: the host reads stdout and parses it whole, so a
/// record that serializes with an embedded newline would still parse but would
/// stop being one line — and any future `.lines().next()` reader would truncate.
#[test]
fn a_record_serializes_to_exactly_one_line_and_round_trips() {
    let rec = Record {
        containers_up: 3,
        wall_clock_secs: 2.0,
        latency: vec![DeviceLatency {
            device: "sim-device-1".to_string(),
            operations: 8,
            total_ms: 41.5,
        }],
        ..Record::default()
    };
    let text = serde_json::to_string(&rec).expect("serializes");
    assert!(!text.contains('\n'), "a record must be one line: {text}");
    let back: Record = serde_json::from_str(&text).expect("its own output parses");
    assert_eq!(back, rec, "the record must survive its own wire format");
}

/// Both invocation forms must name the same pair, because the host spawns the
/// directory form and the task spec documents the flag form.
#[test]
fn the_flag_form_and_the_directory_form_name_the_same_two_files() {
    let flags = input::parse(argv(&["--submission", "/d/demand.json", "--facility", "/d/facility.json"]))
        .expect("the flag form parses");
    let dir = input::parse(argv(&["/d"])).expect("the directory form parses");
    assert_eq!(flags, dir, "the two forms must resolve identically");
    assert_eq!(dir.submission, Path::new("/d").join(DEMAND_FILE));
    assert_eq!(dir.facility, Path::new("/d").join(FACILITY_FILE));
    assert!(!dir.docker, "--docker absent means local");
}

#[test]
fn docker_is_accepted_in_both_forms() {
    assert!(input::parse(argv(&["/d", "--docker"])).expect("dir + docker").docker);
    let flags = argv(&["--submission", "a", "--facility", "b", "--docker"]);
    assert!(input::parse(flags).expect("flags + docker").docker);
}

/// The lifecycle verbs (S-105b), each one its own flag: the host spawns exactly one of
/// them per invocation, and a `--build` read as a `--docker` would start a fleet nobody
/// asked to start.
#[test]
fn each_lifecycle_verb_sets_only_its_own_flag() {
    let build = input::parse(argv(&["/d", "--build"])).expect("dir + build");
    assert!(build.build && !build.status && !build.down && !build.docker);
    let status = input::parse(argv(&["/d", "--status"])).expect("dir + status");
    assert!(status.status && !status.build && !status.down && !status.docker);
    let down = input::parse(argv(&["/d", "--down"])).expect("dir + down");
    assert!(down.down && !down.build && !down.status);
    let stamps = input::parse(argv(&["/d", "--stamps"])).expect("dir + stamps");
    assert!(stamps.stamps && !stamps.logs && !stamps.down && !stamps.docker);
    let devices = input::parse(argv(&["/d", "--devices"])).expect("dir + devices");
    assert!(devices.devices && !devices.stamps && !devices.logs && !devices.docker);
    for verb in ["--build", "--status", "--down", "--logs", "--stamps", "--devices"] {
        assert!(input::USAGE.contains(verb), "usage must name {verb}");
    }
}

/// A half-specified invocation must fail loudly rather than read a file it made
/// up: an empty path would otherwise surface as a confusing "No such file".
#[test]
fn a_missing_half_a_dangling_flag_and_an_unknown_flag_are_all_rejected() {
    let half = input::parse(argv(&["--facility", "b"])).expect_err("no submission");
    assert!(half.contains("required"), "{half}");
    let dangling = input::parse(argv(&["--submission"])).expect_err("no value");
    assert!(dangling.contains("--submission"), "{dangling}");
    let bogus = input::parse(argv(&["--fidelity", "local"])).expect_err("unknown flag");
    assert!(bogus.contains("--fidelity") && bogus.contains("netbridge"), "{bogus}");
}

/// The host stages a bare `[DemandEvent]` array; a hand-authored submission is
/// `{"experiments":[..]}`. Counting must not care which one it got.
#[test]
fn requested_counts_a_bare_array_and_a_submission_object_alike() {
    let dir = tmp("count");
    let array = write(&dir, "array.json", r#"[{"time":0.0},{"time":1.0},{"time":2.0}]"#);
    let object = write(&dir, "object.json", r#"{"experiments":[{"samples":1},{"samples":2}]}"#);
    assert_eq!(input::requested(&array).expect("array counts"), 3);
    assert_eq!(input::requested(&object).expect("object counts"), 2);
    let junk = write(&dir, "junk.json", "42");
    assert!(input::requested(&junk).is_err(), "a scalar is not a set of experiments");
}

/// The spec is the only place `time_factor` comes from, so a facility that stops
/// deserializing is a record whose times cannot be audited.
#[test]
fn the_facility_spec_parses_and_tolerates_a_field_the_host_added_later() {
    let dir = tmp("spec");
    let f = input::facility(&write(&dir, FACILITY_FILE, SPEC)).expect("the spec parses");
    assert_eq!((f.bpa_num, f.ipb_num, f.seed), (1, 1, 7));
    assert_eq!(f.time_factor, 2.0);
    assert_eq!(f.time_budget_secs, 60);
    assert_eq!(f.node_type_ratios, [0.2, 0.2, 0.2, 0.2, 0.2, 0.0], "the layout mix must survive the boundary; five shares read Single/Short as 0");
    let future = SPEC.replace("{", r#"{"some_future_param":1.0,"#);
    input::facility(&write(&dir, "future.json", &future))
        .expect("an unknown host field must NOT break an older bridge");
}

/// #135: the step mix crosses the boundary in the host's own form — 3 weights or 4, the
/// fourth Single/Short's — and a facility file older than the field reads as the host's
/// default mix, which synthesizes the rounds it always did.
#[test]
fn the_class_mix_crosses_in_the_hosts_form() {
    let dir = tmp("mix");
    let read = |name: &str, mix: &str| {
        let text = SPEC.replace(r#""seed":7"#, &format!(r#""seed":7,"class_mix":{mix}"#));
        input::facility(&write(&dir, name, &text)).map(|f| f.class_mix)
    };
    assert_eq!(read("four.json", "[1,2,3,4]").unwrap(), [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(read("three.json", "[1,2,3]").unwrap(), [1.0, 2.0, 3.0, 0.0], "no Single/Short");
    assert!(read("two.json", "[1,2]").is_err(), "two weights name no class mix");
    let old = input::facility(&write(&dir, FACILITY_FILE, SPEC)).expect("the spec parses");
    assert_eq!(old.class_mix, [1.0, 1.0, 1.0, 0.0], "absent: the host's default");
}

/// S-127: the id the log archive files lines under must be spelled the way the HOST stamps
/// every task (`simlab`'s `fidelity/queue.rs::workflow`, pinned to `simtile-edf-11` in
/// `queuetests.rs`). Neither side can import the other, so both are pinned to the same
/// literal — a bridge that spelled it differently would archive lines joining to no stamps,
/// which is the whole defect, silently reinstated.
#[test]
fn the_workflow_id_is_spelled_the_way_the_host_stamps_it() {
    let dir = tmp("workflow");
    let default = input::facility(&write(&dir, FACILITY_FILE, SPEC)).expect("the spec parses");
    assert_eq!(input::workflow(&default), "simtile-fcfs-7", "the host's default policy");
    let edf = SPEC.replace(r#""seed":7"#, r#""seed":11,"scheduler":"edf""#);
    let named = input::facility(&write(&dir, "edf.json", &edf)).expect("the spec parses");
    assert_eq!(input::workflow(&named), "simtile-edf-11", "queuetests.rs pins this literal");
    assert!(!input::UNKNOWN_WORKFLOW.starts_with("simtile-"), "it must not read as an id");
}
