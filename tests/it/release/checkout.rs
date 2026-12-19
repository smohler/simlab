//! An installed CLI or server has no source checkout (#6), and the CLI runs from any directory
//! (#8). What needs one says so by name, with
//! where a checkout comes from and how to point at one, instead of failing later on a missing
//! file. Each runs the binary from a directory outside any checkout, with `SIMLAB_ROOT` unset.
//!
//! The fleet flags run with `SIMLAB_BRIDGE` naming `/usr/bin/true`, a "bridge" that answers
//! every verb with nothing: before #6 `--deploy status` and `--detach` were then performed and
//! printed a fleet of 0 devices; now the refusal comes before any bridge is looked for.

use std::path::PathBuf;
use std::process::{Command, Output};

const REFUSAL: &str = "needs a source checkout (git clone https://github.com/smohler/simlab); set SIMLAB_ROOT to use one";

/// A directory outside any checkout (the system's temp dir is never inside one).
fn outside(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("simlab-installed-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn installed(exe: &str, name: &str, args: &[&str]) -> Output {
    Command::new(exe)
        .args(args)
        .current_dir(outside(name))
        .env_remove("SIMLAB_ROOT")
        .env_remove("SIMLAB_QUEUE")
        .env("SIMLAB_BRIDGE", "/usr/bin/true")
        .output()
        .expect("runs")
}

fn assert_refused(out: &Output, what: &str) {
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "it ran: {}", String::from_utf8_lossy(&out.stdout));
    assert!(said.contains(&format!("{what} {REFUSAL}")), "{said}");
}

#[test]
fn deploy_needs_a_checkout() {
    let out = installed(env!("CARGO_BIN_EXE_simlab"), "deploy", &["--deploy", "status", "--simple"]);
    assert_refused(&out, "--deploy (the Deploy sheet)");
}

#[test]
fn detach_needs_a_checkout() {
    let out = installed(env!("CARGO_BIN_EXE_simlab"), "detach", &["--fidelity", "cloud", "--detach", "--simple"]);
    assert_refused(&out, "--detach");
}

/// Only a build with the cloud transport gets this far: without it `--fidelity cloud` is
/// refused first, for that reason (`bridge::NO_CLOUD`).
#[cfg(feature = "cloud")]
#[test]
fn a_cloud_run_needs_a_checkout_to_bring_its_fleet_up() {
    let out = installed(env!("CARGO_BIN_EXE_simlab"), "cloud", &["--fidelity", "cloud", "--simple"]);
    assert_refused(&out, "--fidelity cloud with no fleet up");
}

/// A local run needs nothing from a checkout.
#[test]
fn a_local_run_needs_no_checkout() {
    let out = installed(env!("CARGO_BIN_EXE_simlab"), "local", &["--simple"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

/// The CLI runs from any directory (#8): outside a checkout a benchmark's report goes where it
/// runs, like `-t` and `--plot`. Before, it made `docs/benchmarks/` there.
#[test]
fn a_benchmark_outside_a_checkout_writes_where_it_runs() {
    let out = installed(env!("CARGO_BIN_EXE_simlab"), "bench", &["--bench", "standard", "--simple"]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let here = outside("bench");
    assert!(here.join("schedulers_report.md").is_file(), "no report in {}", here.display());
    assert!(!here.join("docs").exists(), "it made docs/ in {}", here.display());
}

/// Before #6 the server started and answered every page with a 404, so it is given ten seconds to
/// refuse and killed after them (on an ephemeral port, so it never takes :3030).
#[cfg(feature = "server")]
#[test]
fn the_server_needs_a_checkout() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_server"))
        .current_dir(outside("server"))
        .env_remove("SIMLAB_ROOT")
        .env("ROCKET_PORT", "0")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("starts");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while child.try_wait().expect("waits").is_none() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = child.kill();
    assert_refused(&child.wait_with_output().expect("output"), "the server");
}
