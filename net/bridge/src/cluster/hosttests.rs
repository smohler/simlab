//! The detached run's Job, pinned by parsing what [`super::host::manifest`] writes. Pure: no
//! cluster, no docker. The wire half (build, import, apply, the log saved on `--down`) is
//! checked live, against a 2x5 fleet.

use super::{PARAMS_CONFIG, PARAMS_DIR, PARAMS_FILE, active, command, fleet_time_factor};
use crate::cluster::host;
use super::super::manifest::{self, Inputs};
use crate::input::Facility;
use crate::lab;
use serde_json::Value;

fn facility() -> Facility {
    Facility {
        bpa_num: 2, ipb_num: 5, dist_balance: 0.5, storage_capacity: 8, fail_rate: 0.05,
        downtime: 60.0, sim_duration: 480.0, seed: 42, time_factor: 20.0, time_budget_secs: 900,
        node_type_ratios: [0.2, 0.2, 0.2, 0.2, 0.2, 0.0], class_mix: crate::input::default_class_mix(),
        poll_interval_ms: 100, scheduler: "edf".to_string(),
    }
}

fn items(factor: Option<f64>) -> Vec<Value> {
    let list: Value = serde_json::from_str(&host::manifest("{\"bpa_num\":2}", &facility(), factor)).expect("JSON");
    list["items"].as_array().expect("items").clone()
}

fn job(factor: Option<f64>) -> Value {
    items(factor).into_iter().find(|i| i["kind"] == "Job").expect("a Job")
}

fn argv(job: &Value) -> Vec<String> {
    let cmd = job["spec"]["template"]["spec"]["containers"][0]["command"].as_array().expect("command").clone();
    cmd.iter().map(|a| a.as_str().expect("string").to_string()).collect()
}

/// A retried run starts again from minute 0 on a fleet that already ran half of it, so the
/// Job must neither restart its pod nor make a second one.
#[test]
fn a_finished_or_failed_run_is_never_started_again() {
    let job = job(None);
    assert_eq!(job["spec"]["backoffLimit"], 0);
    assert_eq!(job["spec"]["template"]["spec"]["restartPolicy"], "Never");
}

/// The devices' minute wins over this call's: a run that disagreed with its fleet about the
/// length of a minute would read every device's timing as wrong.
#[test]
fn the_run_takes_the_fleets_minute_when_the_fleet_recorded_one() {
    let fleet = argv(&job(Some(5.0)));
    let at = fleet.iter().position(|a| a == "--time-factor").expect("the flag");
    assert_eq!(fleet[at + 1], "5");
    let fallback = argv(&job(None));
    assert_eq!(fallback[at + 1], "20", "only without a fleet record is the facility's used");
}

/// The fleet's applied manifest is where that minute is read from, so the reader is pinned
/// against the REAL manifest, not a hand-written one.
#[test]
fn the_fleets_minute_is_read_off_the_manifest_that_brought_it_up() {
    let f = facility();
    let lab = lab::build(&f).expect("a 2x5 lab");
    let text = manifest::manifest(&Inputs::local(&f, &lab, "postgres://x", 5));
    assert_eq!(fleet_time_factor(&text), Some(20.0));
    assert_eq!(fleet_time_factor("not json"), None);
}

/// The Job runs IN the cluster: 127.0.0.1:8000 is the laptop's relay and means nothing in a pod.
#[test]
fn the_run_addresses_the_queue_by_its_cluster_name() {
    let env = job(None)["spec"]["template"]["spec"]["containers"][0]["env"].clone();
    let queue = env.as_array().expect("env").iter().find(|e| e["name"] == "SIMLAB_QUEUE").expect("set");
    assert_eq!(queue["value"], "http://server:8000");
}

/// `-p` reads the file the ConfigMap is mounted as, and the ConfigMap carries the staged
/// params verbatim. Either one drifting is a run of a facility nobody asked for.
#[test]
fn the_params_it_reads_are_the_params_that_were_staged() {
    let all = items(None);
    let config = all.iter().find(|i| i["metadata"]["name"] == PARAMS_CONFIG).expect("the ConfigMap");
    assert_eq!(config["data"][PARAMS_FILE], "{\"bpa_num\":2}");
    let job = job(None);
    let mount = &job["spec"]["template"]["spec"]["containers"][0]["volumeMounts"][0];
    assert_eq!(mount["mountPath"], PARAMS_DIR);
    let a = argv(&job);
    assert_eq!(a[..3], ["simlab", "-p", &format!("{PARAMS_DIR}/{PARAMS_FILE}")]);
}

/// The bring-up waits for every `part=fleet` pod to be Ready, and a finished run's pod never
/// is again — so the Job's pods must not be `fleet`, or the next `up` times out on them.
#[test]
fn the_jobs_pods_are_not_counted_as_fleet_pods() {
    let labels = &job(None)["spec"]["template"]["metadata"]["labels"];
    assert_ne!(labels[super::super::PART_LABEL], super::super::PART);
}

/// A laptop run's flags, so `ps` in the pod reads like the command a person would have typed.
#[test]
fn the_command_is_a_cloud_run_with_this_calls_seed_and_budget() {
    let a = command(&facility(), 20.0);
    for (flag, value) in [("--fidelity", "cloud"), ("--seed", "42"), ("--time-budget", "900")] {
        let at = a.iter().position(|x| x == flag).unwrap_or_else(|| panic!("{flag} missing: {a:?}"));
        assert_eq!(a[at + 1], value, "{flag}");
    }
}

/// `.status.active` is empty for no Job and for a finished one; only a count above zero is
/// a run that a new detach would kill.
#[test]
fn only_a_running_job_blocks_a_new_detach() {
    assert!(active("1"));
    assert!(!active(""));
    assert!(!active("0"));
}

/// A Job that printed nothing (killed before its first line) must not blank out a report.
#[test]
fn an_empty_log_is_never_saved_as_a_report() {
    assert_eq!(super::save_log("  \n"), Ok(()));
}
