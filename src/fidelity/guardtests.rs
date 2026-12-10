//! Who owns the fleet, and who takes it down (S-170).
//!
//! Two of these arrived from `stubtests.rs`, which was at its 250-line limit; that move is
//! behaviour-preserving and [`only_a_fleet_this_run_started_gets_taken_down`] is the new
//! one. Every test drives a real subprocess through `SIMLAB_BRIDGE`, serialized by
//! [`with_bridge`]'s mutex.
//!
//! The stubs LOG the verbs they are handed, so "the fleet was taken down" and "the guest was
//! never spawned" are both a file's contents rather than an absence of complaint.

use super::stub::{with_bridge, write_stub};
use super::super::bridge;
use super::*;
use std::path::{Path, PathBuf};

/// A log this test alone writes, cleared first so a previous run cannot answer for it.
fn fresh_log(name: &str) -> PathBuf {
    let log = std::env::temp_dir().join(format!("simlab-{name}-{}", std::process::id()));
    let _ = std::fs::remove_file(&log);
    log
}

/// S-51: whatever the bridge brought up is taken down, and the FAILING run is the path that
/// matters — the server publishes 8000, so a leaked fleet makes the next run fail to bind
/// and blame a fleet it never started. Only a build that can address a fleet has a cloud run
/// to fail; the gate runs the suite under both feature sets (`.just/test.just`).
#[cfg(feature = "cloud")]
#[test]
fn a_failed_cloud_run_still_takes_the_fleet_down() {
    let log = fresh_log("down");
    let body = format!(
        "#!/bin/sh\necho \"$*\" >> {}\ncase \"$*\" in *--down) exit 0;; esac\nexit 7\n",
        log.display()
    );
    let (p, events) = small();
    let _guard = with_bridge(Some(&write_stub("teardown", &body)));
    // The precondition, stated rather than assumed (S-182): this test is about the run that has
    // to bring a fleet UP, so no fleet may be addressed. `with_bridge` holds the lock every
    // writer of this var now takes, so clearing it here holds for the whole test.
    unsafe { std::env::remove_var(super::super::QUEUE_ENV) }
    run(&p, &events, Fidelity::Cloud, &spec_for(&p)).expect_err("exit 7 is an error");
    let seen = std::fs::read_to_string(&log).expect("the stub ran");
    assert!(seen.lines().any(|l| l.ends_with("--down")), "the fleet was left up: {seen}");
}

/// S-170: the refusal comes FIRST. Whether this build can address a fleet is a `#[cfg]`,
/// knowable before anything is staged, and it used to find out only after a bring-up that
/// measured 4 minutes 12 seconds. The missing log is the assertion that carries it: no
/// manifest, no image, no container, no guest at all.
#[cfg(not(feature = "cloud"))]
#[test]
fn a_cloud_run_with_no_transport_is_refused_before_the_guest_is_spawned() {
    let log = fresh_log("notransport");
    let body = format!("#!/bin/sh\necho \"$*\" >> {}\nexit 0\n", log.display());
    let (p, events) = small();
    let _guard = with_bridge(Some(&write_stub("notransport", &body)));
    let e = run(&p, &events, Fidelity::Cloud, &spec_for(&p)).expect_err("nothing can address it");
    assert!(e.contains("--features cloud"), "the error must say how to get one: {e}");
    assert!(!log.exists(), "the guest was spawned: {:?}", std::fs::read_to_string(&log));
}

/// A stub logging every verb it is handed, reporting `before` devices already up.
fn stub_reporting(name: &str, log: &Path, before: usize) -> PathBuf {
    let body = format!(
        "#!/bin/sh\necho \"$*\" >> {}\n\
         case \"$*\" in *--status) echo '{{\"containers_up\":{before},\"startup_secs\":0.0}}'; \
         exit 0;; esac\n\
         echo '{{\"containers_up\":4,\"startup_secs\":1.0}}'\n",
        log.display()
    );
    write_stub(name, &body)
}

/// S-170's other half: a fleet that was already up is not this run's to take down. Measured,
/// 20 healthy devices went away because a run had merely ADOPTED them — `docker compose up`
/// adopts a running project, and the guard then takes the project down. Both directions,
/// because a guard that never fired at all would satisfy the second assertion on its own.
#[test]
fn only_a_fleet_this_run_started_gets_taken_down() {
    let guarded = |name: &str, before: usize| {
        let log = fresh_log(name);
        let (p, events) = small();
        let _env = with_bridge(Some(&stub_reporting(name, &log, before)));
        let (_, fleet) = bridge::bring_up(&events, &spec_for(&p)).expect("the stub answers");
        let ours = fleet.is_some();
        drop(fleet);
        (ours, std::fs::read_to_string(&log).expect("the stub ran"))
    };
    let (ours, fresh) = guarded("ownfresh", 0);
    assert!(ours && fresh.contains("--down"), "a fleet this run started must come down: {fresh}");
    let (ours, busy) = guarded("ownbusy", 20);
    assert!(!ours, "20 devices were already up, so there is no guard of ours to hold");
    assert!(!busy.contains("--down"), "it took down a fleet it did not start: {busy}");
}

/// The desktop's Ctrl-C: quitting runs no `Drop` and no handler, so `release` is what takes a
/// held fleet down. Once and only once: a second call must find nothing left to do, and a
/// guard that dropped already had forgotten its fleet. Unix only, because the registry is.
#[cfg(unix)]
#[test]
fn release_takes_a_held_fleet_down_exactly_once() {
    let log = fresh_log("release");
    let (p, events) = small();
    let _env = with_bridge(Some(&stub_reporting("release", &log, 0)));
    let (_, fleet) = bridge::bring_up(&events, &spec_for(&p)).expect("the stub answers");
    let downs = || {
        let seen = std::fs::read_to_string(&log).expect("the stub ran");
        seen.lines().filter(|l| l.ends_with("--down")).count()
    };
    crate::fidelity::release();
    assert_eq!(downs(), 1, "a held fleet is taken down by release");
    crate::fidelity::release();
    assert_eq!(downs(), 1, "a second release has nothing to do");
    drop(fleet);
}
