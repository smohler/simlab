//! One version source (#5): `[workspace.package] version` in the root `Cargo.toml`. The CLI's
//! `--version` prints it, `crates/desktop/tauri.conf.json` states no version of its own (Tauri then
//! takes the desktop crate's, which is the workspace's; `crates/desktop/src/main.rs` pins the About
//! box to it), and CHANGELOG.md has a section for it, released or about to be tagged `v<version>`.

use std::process::Command;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn read(path: &str) -> String {
    std::fs::read_to_string(format!("{ROOT}/{path}")).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// `version = "..."` under `[workspace.package]`, read from the file, not from cargo.
fn workspace_version() -> String {
    let toml = read("Cargo.toml");
    let package = toml.split("[workspace.package]").nth(1).expect("a [workspace.package] table");
    let line = package.lines().find(|l| l.starts_with("version = ")).expect("its version");
    line["version = ".len()..].trim_matches('"').to_string()
}

/// It failed before #5: the CLI had no `--version` and clap refused the flag.
#[test]
fn the_cli_prints_the_workspace_version() {
    let out = Command::new(env!("CARGO_BIN_EXE_simlab")).arg("--version").output().expect("runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), format!("simlab {}", workspace_version()));
}

#[test]
fn the_app_config_states_no_version_of_its_own() {
    let conf: serde_json::Value = serde_json::from_str(&read("crates/desktop/tauri.conf.json")).expect("json");
    let stated = conf.get("version").and_then(|v| v.as_str());
    assert!(stated.is_none_or(|v| v == workspace_version()), "tauri.conf.json says {stated:?}");
}

/// The release PR renames `[Unreleased]` to `[<version>] - <date>`; until then the section says
/// which tag it becomes, so the changelog and the version cannot name different releases.
#[test]
fn the_changelog_has_a_section_for_the_version() {
    let (log, v) = (read("CHANGELOG.md"), workspace_version());
    let unreleased = log.split("## [Unreleased]").nth(1).map(|s| s.split("\n## [").next().unwrap_or(s));
    let to_be_tagged = unreleased.is_some_and(|s| s.contains(&format!("`v{v}`")));
    assert!(log.contains(&format!("## [{v}] - ")) || to_be_tagged, "no CHANGELOG section for v{v}");
    assert!(log.contains(&format!("[{v}]: https://github.com/smohler/simlab/releases/tag/v{v}")));
}
