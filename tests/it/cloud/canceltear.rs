//! S-54: cancelling a `cloud` run takes the fleet down.
//!
//! A `cloud` run takes minutes, so ending one with Ctrl-C is normal — and `Drop` does not
//! run when a signal kills the process, so the `Fleet` guard alone leaks the whole fleet.
//! The harm is concrete: the fleet's server publishes 8000, so the next `cloud` run fails
//! to bind and blames a fleet it never started.
//!
//! Driven as a real subprocess with a stub `netbridge`, because the thing under test is a
//! signal handler and a process exit — neither is observable inside the test process,
//! which is also why this is not a unit test. No docker daemon is involved: the stub logs
//! the arguments it was called with, and a `--down` line IS the teardown.
//!
//! Unix-and-`cloud`-only, and SAID here because a `cfg`'d-out test is the silent kind of
//! skip: the stub is a shell script, and since S-170 a build with no transport refuses
//! `--fidelity cloud` before it spawns the guest, so there is no bring-up left for a signal
//! to interrupt. `.just/test.just` runs the suite under both feature sets.

#[cfg(all(unix, feature = "cloud"))]
mod cancel {
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    /// Long enough that the bring-up is still in flight when the signal lands, short enough
    /// that the orphaned stub is gone before the suite ends.
    const BRING_UP_SECS: u32 = 5;

    /// The `--status` arm answers "nothing up", so the bring-up below is this run's to guard
    /// (S-170). Without it the sleeping bring-up reply answers `--status` too, the run reads
    /// its 4 containers as a fleet somebody else deployed and registers no guard — and then
    /// the signal has nothing to take down, which is a leak these assertions cannot see.
    fn write_stub(log: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        // Named after its log: the two tests run in parallel, and one shared stub would bake
        // in one shared log and make each test read the other's teardown.
        let exe = log.with_extension("netbridge");
        let body = format!(
            "#!/bin/sh\necho \"$*\" >> {}\ncase \"$*\" in \
             *--status) echo '{{\"containers_up\":0,\"startup_secs\":0.0}}'; exit 0;; \
             *--down) exit 0;; esac\n\
             sleep {BRING_UP_SECS}\necho '{{\"containers_up\":4,\"startup_secs\":1.0}}'\n",
            log.display()
        );
        std::fs::write(&exe, body).expect("stub script");
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        exe
    }

    fn scratch() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("simlab-s54-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    fn log_says(log: &Path, needle: &str) -> bool {
        std::fs::read_to_string(log).is_ok_and(|t| t.lines().any(|l| l.contains(needle)))
    }

    /// Poll rather than sleep-and-hope: the assertion is "within the teardown window", and a
    /// fixed sleep either makes the suite slow or makes it flaky.
    fn wait_for(log: &Path, needle: &str, limit: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < limit {
            if log_says(log, needle) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    fn spawn_cloud_run(exe: &Path) -> Child {
        Command::new(env!("CARGO_BIN_EXE_simlab"))
            .args(["--fidelity", "cloud"])
            .env("SIMLAB_BRIDGE", exe)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the simlab binary is built by the harness")
    }

    /// Only the run, never its children: the stub must NOT get the signal, or the teardown
    /// would be indistinguishable from the shell killing the whole process group.
    fn signal(child: &Child, sig: &str) {
        let status = Command::new("kill")
            .args([sig, &child.id().to_string()])
            .status()
            .expect("kill(1) exists");
        assert!(status.success(), "could not signal the run");
    }

    #[test]
    fn a_signalled_cloud_run_takes_its_fleet_down_before_exiting() {
        let log = scratch().join("sigterm.log");
        let _ = std::fs::remove_file(&log);
        let stub = write_stub(&log);
        let mut child = spawn_cloud_run(&stub);

        // The fleet is registered before the bridge is invoked, so a `--docker` line means
        // the handler is armed and the process is now inside the bring-up.
        let reached = wait_for(&log, "--docker", Duration::from_secs(20));
        assert!(reached, "the run never reached the bridge");
        signal(&child, "-TERM");

        assert!(
            wait_for(&log, "--down", Duration::from_secs(10)),
            "the run died without taking its fleet down: {:?}",
            std::fs::read_to_string(&log)
        );
        let status = child.wait().expect("the run ends");
        assert_eq!(status.code(), Some(130), "an interrupted run must not report success");
    }

    /// The same on SIGINT, which is what Ctrl-C actually sends — and the one the server also
    /// wants, so a handler that silently only covered SIGTERM would miss every real Ctrl-C.
    #[test]
    fn ctrl_c_is_covered_too_not_only_sigterm() {
        let log = scratch().join("sigint.log");
        let _ = std::fs::remove_file(&log);
        let stub = write_stub(&log);
        let mut child = spawn_cloud_run(&stub);

        let reached = wait_for(&log, "--docker", Duration::from_secs(20));
        assert!(reached, "the run never reached the bridge");
        signal(&child, "-INT");

        assert!(wait_for(&log, "--down", Duration::from_secs(10)), "SIGINT leaked the fleet");
        let _ = child.wait();
    }
}
