//! The quality gate's honesty and the pinned toolchain (#69).
//!
//! `just check` used to skip fallow, cargo-crap and qlty silently when they were missing and
//! then print "ALL CHECKS PASS", so on a stranger's machine the pass meant clippy, tsc and
//! the size checks only. The verdict now lives in `.just/perl/verdict.pl`, which these tests
//! run directly (perl ships with macOS and every CI image; `just` need not be installed).

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// Runs the verdict on `input` in `mode`, with `CI` set to `ci` or removed; (exit ok, stdout).
fn verdict(mode: &str, input: &str, ci: Option<&str>) -> (bool, String) {
    let mut cmd = Command::new("perl");
    cmd.arg(Path::new(ROOT).join(".just/perl/verdict.pl")).arg(mode);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).env_remove("CI");
    if let Some(v) = ci { cmd.env("CI", v); }
    let mut child = cmd.spawn().expect("perl runs");
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned())
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(Path::new(ROOT).join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The body of `recipe` in `.just/check.just`: its indented (or blank) lines after the header.
fn recipe(name: &str) -> String {
    let text = read(".just/check.just");
    let start = text.find(&format!("\n{name}:\n")).unwrap_or_else(|| panic!("no recipe {name}"));
    let body = text[start..].lines().skip(2);
    body.take_while(|l| l.is_empty() || l.starts_with(' ')).collect::<Vec<_>>().join("\n")
}

const SKIP: &str = "SKIPPED: fallow missing (JS/TS CRAP, complexity and duplication not checked)\n";

#[test]
fn a_skipped_check_is_never_called_a_full_pass() {
    for mode in ["all", "done"] {
        let (ok, out) = verdict(mode, SKIP, None);
        assert!(ok, "{mode}: a local run with a missing tool still exits 0:\n{out}");
        assert!(!out.contains("ALL CHECKS PASS"), "{mode}: called a skip a pass:\n{out}");
        assert!(out.contains("SKIPPED: fallow missing"), "{mode}: the skip is not named:\n{out}");
    }
}

#[test]
fn a_skipped_check_fails_under_ci() {
    for ci in ["1", "true"] {
        for mode in ["all", "done"] {
            let (ok, out) = verdict(mode, SKIP, Some(ci));
            assert!(!ok, "{mode} with CI={ci} passed a skipped check:\n{out}");
        }
    }
    assert!(verdict("all", SKIP, Some("0")).0, "CI=0 is not CI");
}

#[test]
fn findings_fail_and_a_clean_run_passes() {
    let finding = r#"{"category":"LCOM","location":"a.rs","description":"x"}"#;
    assert!(!verdict("all", &format!("{finding}\n"), None).0);
    let (ok, out) = verdict("all", "", Some("1"));
    assert!(ok && out.contains("ALL CHECKS PASS"), "a clean run under CI:\n{out}");
}

#[test]
fn every_optional_tool_says_when_it_is_skipped() {
    for name in ["_check-crap-rust", "_check-fallow", "_check-lcom"] {
        assert!(recipe(name).contains("echo \"SKIPPED: "), "{name} skips silently");
    }
    for name in ["all", "done"] {
        assert!(recipe(name).contains("verdict.pl"), "check::{name} bypasses the verdict");
    }
    // mise installs qlty elsewhere; a hard-coded path skipped LCOM for every mise user.
    assert!(!read(".just/check.just").contains(".qlty/bin"), "qlty must be found on PATH");
}

#[test]
fn mise_pins_every_tool_and_the_wasm_target() {
    let mise = read("mise.toml");
    let tools = &mise[mise.find("[tools]").expect("a [tools] table")..];
    assert!(!tools.contains("latest"), "an unpinned tool in mise.toml:\n{tools}");
    assert!(tools.contains("wasm32-unknown-unknown"), "rust lacks the wasm target");
    assert!(tools.contains("wasm-pack"), "wasm-pack is not pinned");
}

/// CI (#68) runs on every pull request, with the same commands a contributor runs, and the
/// clippy gate in both builds; the slow CRAP pass runs nightly and fails on any skipped tool.
#[test]
fn ci_runs_tests_lints_and_deny_on_every_pull_request() {
    let ci = read(".github/workflows/ci.yml");
    assert!(ci.contains("pull_request:"), "CI must run on pull requests");
    for step in [
        "just test::rust", "just test::web", "cargo fmt --all --check", "cargo deny check",
        "cargo clippy --workspace --all-targets --features server,cloud -- -D warnings",
        "cargo clippy --target wasm32-unknown-unknown -- -D warnings", "jdx/mise-action",
        // The cheap half of `just check`: the 16-line limit, file and directory size, tsc.
        "just check::_check-clippy", "just check::_check-file-length",
        "just check::_check-directory-size", "just check::_check-typescript",
        "rustc --version",
    ] {
        assert!(ci.contains(step), "ci.yml lacks `{step}`");
    }
    let nightly = read(".github/workflows/quality.yml");
    assert!(nightly.contains("schedule:") && nightly.contains("just check::_check-crap-rust"));
    assert!(nightly.contains("[ -z \"$out\" ]"), "a SKIPPED line must fail the nightly job");
    assert!(ci.contains("[ -z \"$out\" ]"), "a finding must fail the per-PR limits step");
    assert!(nightly.contains("--toolchain 1.94"), "llvm-tools must land on the pinned toolchain");
}
