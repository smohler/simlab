//! What every `deploy/*.Dockerfile` must say, pinned by reading them (S-150).
//!
//! These replace two tests that compared `net/workspace.toml` against the root `Cargo.toml`
//! and checked its `members` list. That file is gone, and with it the whole failure class:
//! the build context is now the REPO ROOT, so there is exactly one manifest and one lock and
//! no copy to drift. What CAN still regress silently is the pair of flags that makes the new
//! arrangement worth anything — drop `--locked` and an image resolves fresh from crates.io
//! again while still building, which is how a morning's resolve took a `tinyvec` that does
//! not compile; drop `.dockerignore` and `COPY . .` ships a 1.2 GB `target/`; float the builder's
//! Debian off the runtime's and the binary stops running at all (S-162).
//!
//! Cheap by construction: text, no daemon. An image build is minutes, so nothing here builds.

use std::path::{Path, PathBuf};

/// `net/bridge` up two levels.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn read(rel: &str) -> String {
    let path = repo_root().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// One Dockerfile's DIRECTIVES, comments dropped. Every one of these files explains at the
/// top what it used to do wrong, so matching raw text would find `workspace.toml` and a stub
/// `fn main()` in the prose that exists to say they are gone.
fn directives(name: &str) -> String {
    let text = read(&format!("deploy/{name}.Dockerfile"));
    let live = text.lines().filter(|l| !l.trim_start().starts_with('#'));
    live.collect::<Vec<_>>().join("\n")
}

/// The one `cargo build` each image runs, or a placeholder that fails every assertion here.
fn build_step(name: &str) -> String {
    let all = directives(name);
    let found = all.lines().find(|l| l.contains("cargo build")).unwrap_or("(no cargo build)");
    found.to_string()
}

/// Every Dockerfile in `deploy/`, by file stem (`packages` maps a stem to the packages it
/// builds), so a new image is picked up here without being listed. Discovered rather than hardcoded: a list is the
/// thing that goes stale, and an image nobody tests is exactly what this file exists for.
fn images() -> Vec<String> {
    let dir = std::fs::read_dir(repo_root().join("deploy")).expect("deploy/");
    let mut found: Vec<String> = dir
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().to_string()))
        .filter_map(|n| n.strip_suffix(".Dockerfile").map(str::to_string))
        .collect();
    found.sort();
    assert!(found.len() >= 2, "deploy/ lost its Dockerfiles: {found:?}");
    found
}

/// `--locked` is the payload of the whole move. Without it a build that happens to resolve
/// is indistinguishable from one pinned to the lockfile the host tested, and the difference
/// only shows up as a compile error in a transitive crate nobody chose.
#[test]
fn every_image_builds_against_the_committed_lockfile() {
    for name in images() {
        let build = build_step(&name);
        assert!(build.contains("--locked"), "deploy/{name}.Dockerfile: {build}");
    }
}

/// The packages each image's `cargo build` must name. The stem WAS the package, one image
/// per crate, until `fleet.Dockerfile` folded `server`, `database` and `client` into one
/// build; every other stem still names exactly itself.
fn packages(stem: &str) -> Vec<&str> {
    match stem {
        "fleet" => vec!["server", "database", "client"],
        other => vec![other],
    }
}

/// `-p <package>` is mandatory, not stylistic: `workspace_default_members` is `[simlab]`
/// (implicit, see the root `Cargo.toml`), so `cargo build --bin database` from the root fails
/// with `no bin target named 'database' in default-run packages`. The packages must be the
/// file's own, or an image would quietly build somebody else.
#[test]
fn every_image_names_its_own_package() {
    for name in images() {
        let build = build_step(&name);
        for pkg in packages(&name) {
            assert!(build.contains(&format!("-p {pkg} ")), "deploy/{name}.Dockerfile: {build}");
        }
    }
}

/// The cluster runs `netserver`, `database` and `client` out of this one image, by name, from
/// `/usr/local/bin`; a binary built but never copied into the runtime stage only shows up as a
/// pod stuck in `RunContainerError`. `curl` is the devices' `wait-deps` initContainer and the
/// live stamps read (contract section 3), `socat` the `simlab-queue` relay (section 5).
#[test]
fn the_fleet_image_installs_every_binary_the_cluster_runs() {
    let live = directives("fleet");
    for bin in ["netserver", "database", "client"] {
        let copy = format!("COPY --from=builder /app/target/release/{bin} /usr/local/bin/{bin}");
        assert!(live.contains(&copy), "deploy/fleet.Dockerfile does not install {bin}");
    }
    let install = live.lines().find(|l| l.contains("apt-get install")).unwrap_or("");
    for tool in ["curl", "socat"] {
        assert!(install.split_whitespace().any(|w| w == tool), "fleet image lacks {tool}");
    }
}

/// Every user of the fleet image names its command (the manifest's containers, the
/// initContainer's `sh -c`, the relay's `--entrypoint socat`), so a default would only ever
/// be the wrong one for the others.
#[test]
fn the_fleet_image_names_no_default_command() {
    for line in directives("fleet").lines() {
        let word = line.split_whitespace().next().unwrap_or("").to_ascii_uppercase();
        assert!(word != "ENTRYPOINT" && word != "CMD", "deploy/fleet.Dockerfile: {line}");
    }
}

/// The builder and the runtime must be the SAME Debian: glibc is forward- but not
/// backward-compatible, so a binary built on trixie (`rust:latest`, glibc 2.41) that reaches for
/// a 2.4x symbol dies on bookworm-slim (2.36) at exec, before `main`, naming glibc rather than
/// the Dockerfile. Pinned as a pair because `latest` moves on its own (S-162).
#[test]
fn every_image_builds_on_the_same_debian_it_runs_on() {
    for name in images() {
        let live = directives(&name);
        let froms: Vec<&str> = live.lines().filter(|l| l.starts_with("FROM ")).collect();
        let runtime = froms.last().expect("a runtime stage");
        let codename = runtime.trim_start_matches("FROM debian:").trim_end_matches("-slim");
        assert!(
            froms[0].contains(codename),
            "deploy/{name}.Dockerfile builds on `{}` and runs on `{runtime}`",
            froms[0]
        );
    }
}

/// The manifest and the six stub `fn main() {}` crates each Dockerfile used to fabricate are
/// deleted, and re-adding either is a silent regression: a fabricated workspace resolves
/// itself, so `--locked` above would still pass while pinning a lock the host never wrote.
#[test]
fn no_image_fabricates_a_workspace_to_build_against() {
    for name in images() {
        let live = directives(&name);
        assert!(!live.contains("workspace.toml"), "deploy/{name}.Dockerfile fakes a manifest");
        assert!(!live.contains("fn main()"), "deploy/{name}.Dockerfile stubs a crate");
    }
}

/// The context is the repo root now, which is 1.2 GB of `target/` and a 191 MB `web/` unless
/// both are pruned.
#[test]
fn the_root_context_is_pruned_of_the_build_and_of_its_own_output() {
    let text = read(".dockerignore");
    let ignored: Vec<&str> = text.lines().map(str::trim).collect();
    for path in ["target/", "web/"] {
        assert!(ignored.contains(&path), ".dockerignore does not prune {path}");
    }
}

/// The user the runtime stage ends on: the last `USER` after the last `FROM`, or `None` when
/// the stage names none (and so runs as root).
fn runtime_user(name: &str) -> Option<String> {
    let live = directives(name);
    let stage = live.rsplit("\nFROM ").next().unwrap_or("");
    let mut users = stage.lines().filter_map(|l| l.trim().strip_prefix("USER "));
    users.next_back().map(|u| u.trim().to_string())
}

/// No image runs as root (#66). The user is a NUMBER, because Kubernetes' `runAsNonRoot` can
/// only verify a numeric uid; a name, or `root`/`0`, would pass a glance and fail that check.
#[test]
fn every_image_runs_as_a_numeric_non_root_user() {
    for name in images() {
        let user = runtime_user(&name).unwrap_or_else(|| panic!("deploy/{name}.Dockerfile runs as root"));
        let uid = user.split(':').next().unwrap_or("");
        let numeric = uid.parse::<u32>().unwrap_or_else(|_| panic!("deploy/{name}.Dockerfile: USER {user}"));
        assert_ne!(numeric, 0, "deploy/{name}.Dockerfile: USER {user} is root");
    }
}
