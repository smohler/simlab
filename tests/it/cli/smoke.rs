//! Smoke tests for CLI functionality
//! These tests ensure basic CLI commands work end-to-end
//!
//! Collapsed in the merge into `it`: the four `--simple` flag variants are one
//! invocation, the six `--bench` modes one loop, and the bogus-type exit code shares
//! a test with the advertised-set check that already ran the bogus type.

use std::process::Command;

fn run_cli_raw(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_simlab"))
        .args(args)
        .output()
        .expect("Failed to run CLI")
}

fn run_cli(args: &[&str]) -> Result<String, String> {
    let output = run_cli_raw(args);
    if !output.status.success() {
        return Err(format!("CLI failed: {}", String::from_utf8_lossy(&output.stderr)));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// A plain run, with the seed and workload-range flags all parsed in one invocation.
#[test]
fn test_cli_simple() {
    let output = run_cli(&[
        "--simple", "-s", "42", "--samples-min", "2", "--samples-max", "2",
        "--steps-min", "2", "--steps-max", "2",
    ])
    .expect("Simple simulation should succeed");
    assert!(output.contains("Simulation Results"));
    assert!(output.contains("Experiments:"));
    assert!(output.contains("Completed:"));
}

#[test]
fn test_cli_help() {
    let output = run_cli(&["--help"]).expect("Help should succeed");
    assert!(output.contains("Usage:"));
    assert!(output.contains("Options:"));
}

// --- `--bench` smoke coverage -------------------------------------------------
//
// Nothing here invoked `--bench` at all before, which is how five renamed flags
// (`--bench-*`, `--facility-size`) survived unnoticed since 2558fdd. Each mode
// is asserted on its stdout summary header: the banners and progress go to
// stderr, so a mode that parsed but printed nothing would still look alive on a
// combined stream.

/// Every `--bench` type and the stdout header its summary must contain.
/// `quick` and `standard` share a formatter, hence the same header.
const BENCH_MODES: &[(&str, &str)] = &[
    ("quick", "=== Scheduler Benchmark ==="),
    ("standard", "=== Scheduler Benchmark ==="),
    ("resilience", "=== 2D Failure Analysis Summary ==="),
    ("priority", "=== Priority Distribution Analysis Summary ==="),
    ("transit", "=== Transit Sensitivity Analysis ==="),
    ("backlog", "=== Backlog Stress Analysis ==="),
];

/// A 3x6 = 18-instrument facility with 60 experiments: every mode finishes
/// well under a second, so all six stay in the default suite. Built as a params
/// file rather than flags because the multi-scenario modes read
/// `total_experiments` from the config, not from `--bench-experiments`.
fn tiny_params_path(mode: &str) -> std::path::PathBuf {
    // Per mode and per process: two tests writing one shared path race a truncate
    // against a read.
    let name = format!("simlab_smoke_bench_{}_{mode}.json", std::process::id());
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, r#"{"bpa_num":3,"ipb_num":6,"samples_min":1,"samples_max":3,
        "steps_min":1,"steps_max":3,"total_experiments":60,"storage_capacity":30}"#)
        .expect("temp params file should be writable");
    path
}

fn run_bench(mode: &str) -> std::process::Output {
    let params = tiny_params_path(mode);
    run_cli_raw(&["-p", params.to_str().unwrap(), "--bench", mode,
        "--bench-experiments", "60", "--seed", "42"])
}

fn assert_bench_mode(mode: &str, header: &str) {
    let output = run_bench(mode);
    assert!(output.status.success(), "--bench {} exited {:?}: {}", mode,
        output.status.code(), String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(header),
        "--bench {} stdout is missing {:?}", mode, header);
}

/// All six modes in one test: they share one harness and one failure shape, and the
/// message names the mode that broke.
#[test]
fn every_bench_mode_prints_its_summary() {
    for (mode, header) in BENCH_MODES {
        assert_bench_mode(mode, header);
    }
}

/// Pull the advertised list out of `dispatch.rs`'s own error message, so the
/// claim the binary makes to the user is what gets tested.
fn advertised_bench_types(stderr: &str) -> Vec<String> {
    let list = stderr.split("Valid types: ").nth(1)
        .expect("the error must advertise its valid types");
    list.trim().trim_end_matches('.').split(", ")
        .map(|s| s.trim().to_string()).collect()
}

/// A bogus type exits non-zero, and the set it advertises is exactly the tested set:
/// a type advertised but untested is an unproven promise, and a type tested but
/// unadvertised is unreachable for the user.
#[test]
fn the_advertised_bench_types_are_exactly_the_tested_ones() {
    let output = run_bench("nosuchmode");
    assert!(!output.status.success(), "a bogus --bench type must not exit 0");
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let tested: Vec<String> = BENCH_MODES.iter().map(|(m, _)| m.to_string()).collect();
    assert_eq!(sorted(advertised_bench_types(&stderr)), sorted(tested),
        "the advertised bench types and the smoke-tested ones must agree as sets");
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names.dedup();
    names
}

/// `--compare schedulers` used to resolve each name with `from_name`, which falls back to
/// fcfs silently: `fcfs,bogus` printed a `bogus` row with fcfs's exact numbers, ranked 2nd.
/// Every name is now checked before any rule runs, the way `--scheduler` is.
#[test]
fn compare_schedulers_refuses_an_unknown_rule_by_name() {
    let out = run_cli_raw(&["--compare", "schedulers", "fcfs,bogus"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "a typo must not run as fcfs");
    assert!(stderr.contains("unknown scheduler 'bogus'"), "{stderr}");
    assert!(!String::from_utf8_lossy(&out.stdout).contains("bogus"), "no row for the typo");
}
