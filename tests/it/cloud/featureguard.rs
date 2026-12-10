//! S-41: the `cloud` edge stays out of every build that is not asking for it.
//!
//! Read by `cargo tree`, not by reading `Cargo.toml` and believing it: a feature can be
//! enabled transitively by a dependency's own feature list, and the manifest would still
//! look innocent. The tree is what the compiler actually gets.
//!
//! **The task's tokio clause is not what is asserted here, because it cannot be.**
//! `default = ["server"]`, `server` pulls rocket, and rocket pulls tokio
//! unconditionally: `cargo tree -p simlab | grep -c tokio` is 15 with defaults and 0
//! with `--no-default-features`, and both readings predate the `cloud` feature (measured
//! at S-34, re-measured here). The invariant the clause was reaching for is that the
//! CLOUD edge — net's wire vocabulary and the HTTP client — stays
//! out of the default graph, and that one holds exactly. Substitution flagged in
//! `todo.md`, not silently re-scoped.

use std::process::Command;

/// The crates that only a networked build has any business linking. `tokio` is
/// deliberately absent: rocket brings it in for the default `server` feature, which is
/// the web UI's runtime and has nothing to do with the fleet.
const CLOUD_ONLY: [&str; 4] = ["axum", "reqwest", "shared", "client"];

fn tree(features: &[&str]) -> String {
    let mut cmd = Command::new(env!("CARGO"));
    // `--prefix none`: one bare `name version` per line. With the tree glyphs, cargo picks
    // ASCII ones where it decides the terminal lacks Unicode (as on CI), which `package`
    // did not strip, so every lookup missed.
    cmd.args(["tree", "-p", "simlab", "-e", "normal", "--prefix", "none"]).args(features);
    let out = cmd.output().expect("cargo tree runs");
    let why = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "cargo tree {features:?}: {why}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// The package name on one `cargo tree --prefix none` line, version stripped.
fn package(line: &str) -> &str {
    line.split(' ').next().unwrap_or(line)
}

fn links(tree: &str, crate_name: &str) -> bool {
    tree.lines().any(|l| package(l) == crate_name)
}

/// The guard proper: nothing net-shaped in the graph a plain `cargo build` compiles.
#[test]
fn the_default_build_links_nothing_from_the_cloud_edge() {
    let default = tree(&[]);
    for name in CLOUD_ONLY {
        assert!(!links(&default, name), "the default graph links {name}:\n{default}");
    }
}

/// The same guard for the wasm build, which is `--no-default-features` and therefore a
/// strictly smaller graph — asserted rather than argued, because "smaller" would stop
/// being true the moment `cloud` appeared in another crate's feature list.
#[test]
fn the_wasm_build_cannot_see_the_cloud_feature() {
    let bare = tree(&["--no-default-features"]);
    for name in CLOUD_ONLY {
        assert!(!links(&bare, name), "the no-default-features graph links {name}:\n{bare}");
    }
    let manifest = std::fs::read_to_string("wasm/Cargo.toml").expect("wasm/Cargo.toml");
    let edge = manifest.lines().find(|l| l.starts_with("simlab =")).expect("the simlab dep");
    assert!(edge.contains("default-features = false"), "{edge}");
    assert!(!manifest.contains("cloud"), "wasm names the cloud feature:\n{manifest}");
}

/// A guard that passes because the thing it guards is broken is worse than no guard: if
/// `--features cloud` stopped pulling the edge, the two tests above would still be green
/// and `Cloud` would be unbuildable.
#[test]
fn the_cloud_feature_really_does_pull_the_edge() {
    let cloud = tree(&["--features", "cloud"]);
    for name in ["shared", "reqwest"] {
        assert!(links(&cloud, name), "--features cloud does not link {name}");
    }
}

/// `cloud` must never join `default`. The whole point of the feature is that a plain
/// build cannot become a networked binary by accident.
#[test]
fn cloud_is_not_a_default_feature() {
    let manifest = std::fs::read_to_string("Cargo.toml").expect("Cargo.toml");
    let line = manifest.lines().find(|l| l.starts_with("default =")).expect("a default list");
    assert!(!line.contains("cloud"), "{line}");
}

/// The tokio reading, recorded rather than asserted as an absence: it is present under
/// defaults, absent without them, and in neither case does it come from the fleet. A
/// failure here means rocket's runtime moved, not that the cloud edge leaked.
#[test]
fn tokio_under_defaults_comes_from_rocket_and_not_from_the_fleet() {
    assert!(links(&tree(&[]), "tokio"), "the default graph is expected to link tokio");
    assert!(!links(&tree(&["--no-default-features"]), "tokio"), "bare graph links tokio");
    assert!(links(&tree(&[]), "rocket"), "rocket is what brings it");
}

/// Generous: the claim is seconds rather than minutes, and the refusal is decided by a
/// `#[cfg]` — so anything at all is already the wrong order of magnitude.
#[cfg(all(unix, not(feature = "cloud")))]
const BOUND: std::time::Duration = std::time::Duration::from_secs(30);

/// A `netbridge` that logs and exits 0. Whether it ran AT ALL is the assertion, so the
/// script's only job is to leave a file behind if the host ever spawned it.
#[cfg(all(unix, not(feature = "cloud")))]
fn logging_stub() -> (std::path::PathBuf, std::path::PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("simlab-s170-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a stub dir");
    let (stub, log) = (dir.join("netbridge"), dir.join("spawned"));
    let _ = std::fs::remove_file(&log);
    let body = format!("#!/bin/sh\necho \"$*\" >> {}\n", log.display());
    std::fs::write(&stub, body).expect("a stub bridge");
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    (stub, log)
}

/// The edge's absence as the USER meets it (S-170): the shipped binary refuses in seconds
/// and never spawns the guest, where it used to build a whole fleet and THEN refuse.
#[cfg(all(unix, not(feature = "cloud")))]
#[test]
fn a_default_binary_refuses_the_cloud_fidelity_without_spawning_a_guest() {
    let (stub, log) = logging_stub();
    let started = std::time::Instant::now();
    let out = Command::new(env!("CARGO_BIN_EXE_simlab"))
        .args(["--fidelity", "cloud"])
        .env("SIMLAB_BRIDGE", &stub)
        .output()
        .expect("the binary cargo just built");
    let took = started.elapsed();
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "a binary with no transport accepted the run: {said}");
    assert!(said.contains("--features cloud"), "refused without saying how to fix it: {said}");
    assert!(!log.exists(), "it spawned the guest: {:?}", std::fs::read_to_string(&log));
    assert!(took < BOUND, "took {took:?}; the 4m12s this used to take IS the defect");
    // S-169 announces the bring-up on stderr and to the progress sink, and S-170's message
    // says "No fleet was built or touched". Only the ORDER keeps both true: moving the
    // announce above the refusal would have this build promise 8 containers and deliver none.
    assert!(!said.contains("bringing up"), "it announced a bring-up it then refused: {said}");
}
