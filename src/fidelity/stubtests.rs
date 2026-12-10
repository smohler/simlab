//! The stub-bridge half of [`super`]'s tests, moved here at S-52b when `tests.rs` hit
//! its 250-line limit. The move is behaviour-preserving; what is new is that a stub
//! prints a FLEET REPORT rather than twelve aggregate metrics, because the guest stopped
//! being a simulator (S-20..S-23) and its record stopped being a result (S-52).
//!
//! Every test here drives a real subprocess, so the bridge search order, the staging and
//! the teardown are exercised as the shell will exercise them — not mocked.

use super::super::bridge;
use super::*;
use std::path::{Path, PathBuf};
use std::sync::MutexGuard;

/// `SIMLAB_BRIDGE` is process-global, so every test that touches it serializes
/// here. `set_var` is unsafe in edition 2024 — which is precisely why it is
/// confined to this one helper.
///
/// The lock moved to `FLEET_ENV` at S-182: `SIMLAB_QUEUE` is written from
/// `serverlib` too, and a lock only one of the two writers holds serializes nothing.
pub(super) fn with_bridge(exe: Option<&Path>) -> MutexGuard<'static, ()> {
    let guard = crate::fidelity::FLEET_ENV.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        match exe {
            Some(p) => std::env::set_var(BRIDGE_ENV, p),
            None => std::env::remove_var(BRIDGE_ENV),
        }
    }
    guard
}

/// Restores `CARGO_TARGET_DIR` on drop, so the rest of the suite still sees the
/// real one. Held alongside the `ENV` guard, which is what serializes it. Cloud-only
/// since S-170, with the one test that needs it.
#[cfg(feature = "cloud")]
struct Scratch(Option<String>);

#[cfg(feature = "cloud")]
impl Drop for Scratch {
    fn drop(&mut self) {
        unsafe {
            match self.0.take() {
                Some(old) => std::env::set_var("CARGO_TARGET_DIR", old),
                None => std::env::remove_var("CARGO_TARGET_DIR"),
            }
        }
    }
}

/// Point the default search at a directory that holds no bridge. Necessary
/// because the real `target/debug/` DOES hold one as soon as the workspace
/// builds `netbridge` (B-29) — asserting global absence would then spawn the
/// real bridge and fail as a false alarm about translation.
#[cfg(feature = "cloud")]
fn with_empty_target() -> Scratch {
    let old = std::env::var("CARGO_TARGET_DIR").ok();
    let dir = std::env::temp_dir().join(format!("simlab-notarget-{}", std::process::id()));
    unsafe { std::env::set_var("CARGO_TARGET_DIR", &dir) }
    Scratch(old)
}

/// A bridge that prints one fixed record and exits 0.
pub(super) fn write_stub(name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("simlab-stub-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("stub dir");
    let exe = dir.join("netbridge");
    std::fs::write(&exe, body).expect("stub script");
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    exe
}

/// Answers `--status` with a fleet that is NOT up, so the bring-up below is this run's to
/// guard (S-170). A stub replying with the bring-up's own record there would read as a
/// fleet somebody else had already deployed, and every test here means a fresh one.
fn stub_printing(name: &str, containers: usize) -> PathBuf {
    write_stub(name, &format!("#!/bin/sh\n{NOTHING_UP}\ncat <<'EOF'\n{}\nEOF\n",
                              report_json(containers)))
}

/// The `--status` arm a stub needs to read as "no fleet here yet". `startup_secs` is spelled
/// out because `Record` does not default it: a record missing it does not parse, and an
/// unparseable status reads as nothing up too — which would pass for the wrong reason.
const NOTHING_UP: &str =
    "case \"$*\" in *--status) echo '{\"containers_up\":0,\"startup_secs\":0.0}'; exit 0;; esac";

/// The bring-up alone, which is as far as a build without the `cloud` transport can
/// go: the fleet report is read, and addressing the fleet is the next step.
fn brought_up(exe: &Path) -> Record {
    let (p, events) = small();
    let _guard = with_bridge(Some(exe));
    let (rec, fleet) = bridge::bring_up(&events, &spec_for(&p)).expect("the stub bridge answers");
    drop(fleet);
    rec
}

/// S-52b: the two fleet facts survive the boundary. They are the whole record now —
/// a metric read from here would be a number the guest cannot have.
#[test]
fn a_stub_fleet_report_is_read() {
    let got = brought_up(&stub_printing("report", 18));
    assert_eq!(got.containers_up, 18);
    assert_eq!(got.startup_secs, 4.25, "REAL seconds, never simulated minutes");
}

/// A short fleet must read as short: `containers_up` is the daemon's count, so it is
/// the one number that can contradict `bpa_num × ipb_num`, and flattening it to the
/// facility's size is exactly the failure S-52 exists to report.
#[test]
fn a_fleet_short_of_the_lab_reports_the_count_it_actually_had() {
    let got = brought_up(&stub_printing("short", 11));
    assert_eq!(got.containers_up, 11, "the facility's 100 instruments are not evidence");
}

/// The demand and the facility spec both reach the temp dir the bridge is told
/// about — a bridge that got only one of them cannot reproduce the run.
#[test]
fn both_json_files_are_staged_where_the_bridge_is_pointed() {
    let script = format!(
        "#!/bin/sh\n{NOTHING_UP}\ntest -f \"$1/{DEMAND_FILE}\" || exit 3\n\
         test -f \"$1/{FACILITY_FILE}\" || exit 4\ncat <<'EOF'\n{}\nEOF\n",
        report_json(4)
    );
    let got = brought_up(&write_stub("staged", &script));
    assert_eq!(got.containers_up, 4);
}

// The three tests below assert what `--fidelity cloud` says about the BRIDGE, and since
// S-170 a build with no transport answers before the bridge is even resolved — so they are
// cloud-build tests now. The gate runs the suite under both feature sets (`.just/test.just`),
// and `--deploy` reaches the same resolution in either one.

/// A failing bridge is reported, never swallowed into a memory run.
#[cfg(feature = "cloud")]
#[test]
fn a_failing_bridge_surfaces_its_exit_status_and_stderr() {
    let exe = write_stub("angry", "#!/bin/sh\necho 'nats unreachable' >&2\nexit 9\n");
    let (p, events) = small();
    let _guard = with_bridge(Some(&exe));
    let e = run(&p, &events, Fidelity::Cloud, &spec_for(&p)).expect_err("exit 9 is an error");
    assert!(e.contains("nats unreachable"), "{e}");
}

/// The whole point of T-210: no bridge means an error naming the path tried.
#[cfg(feature = "cloud")]
#[test]
fn a_missing_bridge_names_the_paths_it_looked_for() {
    let (p, events) = small();
    let _guard = with_bridge(Some(Path::new("/nonexistent/simlab/netbridge")));
    let e = run(&p, &events, Fidelity::Cloud, &spec_for(&p)).expect_err("no such bridge");
    assert!(e.contains("/nonexistent/simlab/netbridge"), "{e}");
    assert!(e.contains(BRIDGE_ENV), "the error must say how to point at one: {e}");
}

// The three tests about WHO owns the fleet — teardown on a failed run, the refusal a build
// with no transport gives, and the fleet that was already up — moved to `guardtests.rs` at
// S-170, where the ownership check they pin now lives.

/// S-53's claim, minus the daemon: the panel's INST/BENCH is what decides how many
/// containers get deployed, so raising it must raise the count the readout renders.
/// The stub computes its count from the staged `facility.json` (one device per
/// instrument, as `devices.json` does), which pins the link that carries it:
/// a spec field that stopped being copied would report the same fleet twice.
#[test]
fn raising_instruments_per_bench_raises_the_containers_the_fleet_reports() {
    let script = format!(
        "#!/bin/sh\n{NOTHING_UP}\nf=\"$1/{FACILITY_FILE}\"\n\
         b=$(sed -n 's/.*\"bpa_num\":\\([0-9]*\\).*/\\1/p' \"$f\")\n\
         i=$(sed -n 's/.*\"ipb_num\":\\([0-9]*\\).*/\\1/p' \"$f\")\n\
         printf '{{\"containers_up\":%d,\"startup_secs\":1.0}}\\n' $((b * i))\n"
    );
    let exe = write_stub("perinstrument", &script);
    let counted = |ipb: usize| {
        let p = Parameters { bpa_num: 3, ipb_num: ipb, total_experiments: 5, ..Default::default() };
        let events = crate::demand::generate(&p, 7);
        let _guard = with_bridge(Some(&exe));
        let (rec, fleet) = bridge::bring_up(&events, &spec_for(&p)).expect("the stub answers");
        drop(fleet);
        rec.containers_up
    };
    assert_eq!(counted(6), 18, "3 benches x 6 instruments");
    assert_eq!(counted(12), 36, "the same lab with twice the instruments");
}

/// Without the override the search order is documented: target/{debug,release}.
/// The assertion is about the ERROR TEXT, never about the real target dir being
/// empty — see `with_empty_target`.
#[cfg(feature = "cloud")]
#[test]
fn the_default_search_order_is_the_two_target_profiles() {
    let (p, events) = small();
    let _guard = with_bridge(None);
    let _scratch = with_empty_target();
    let e = run(&p, &events, Fidelity::Cloud, &spec_for(&p)).expect_err("no bridge here");
    assert!(e.contains("debug") && e.contains("release"), "{e}");
    assert!(e.contains(BRIDGE_BIN), "{e}");
}
