//! Who takes a fleet down, on which paths, and whose fleet it is.
//!
//! Three things, one subject. [`Fleet`] is the drop guard that covers every path out of a
//! run. [`guard`] decides whether to build one at all, because a fleet that was already up
//! is not this run's to remove (S-170). The signal handler below covers the path `Drop`
//! misses. The first two arrived from `bridge.rs` at S-170, behaviour-preserving.
//!
//! Cancel tears down (S-54). A `cloud` run takes minutes, so Ctrl-C in the middle of
//! one is the normal way to end it — and `Drop` does not run when a signal kills the
//! process, so [`Fleet`]'s guard alone leaks the whole fleet. The harm is
//! concrete: the fleet's server publishes 8000, so the NEXT `cloud` run fails to bind and
//! blames a fleet it never started.
//!
//! The mechanism is a signal handler that does one relaxed atomic store — the only thing
//! that is async-signal-safe — plus a watcher thread that does the forking and the
//! allocating, where both are legal. Polling at [`POLL`] rather than a self-pipe because
//! a tenth of a second is well inside any teardown window and costs nothing next to a
//! container fleet.
//!
//! It arms only when a fleet is actually up, which matters for the server: from that
//! moment SIGINT is ours, not Rocket's, so an interrupted `cloud` request loses Rocket's
//! grace period. That is the trade — one aborted response against an orphaned fleet.
//!
//! Non-unix is a no-op pair: `std` has no signal API to hook, and the wasm build has no
//! subprocess to spawn either.

use super::bridge;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(unix)]
pub(super) use unix::{forget, watch};
#[cfg(unix)]
pub use unix::release;

#[cfg(not(unix))]
pub(super) fn watch(_exe: &Path, _dir: &Path) {}

#[cfg(not(unix))]
pub(super) fn forget(_exe: &Path, _dir: &Path) {}

/// Nothing to take down where no handler was ever armed.
#[cfg(not(unix))]
pub fn release() {}

/// The guard for the fleet this run is about to bring up, or `None` when one is running
/// already. A bring-up over a running fleet ADOPTS it (compose did; the cluster's
/// `apply` does), so a guard over one
/// takes down a fleet somebody else deployed — measured, 20 healthy devices gone (S-170).
/// Leaving an existing fleet up is what the `cloud` arm does when it can see the queue too.
pub(super) fn guard(exe: &Path, dir: &Path) -> Option<Fleet> {
    let up = already_up(exe, dir);
    if up > 0 {
        crate::journal::say(format!("Note: {up} devices are already up; that fleet is \
                   not this run's to take down, so it will be left running"));
        return None;
    }
    Some(Fleet::new(exe.to_path_buf(), dir.to_path_buf()))
}

/// The devices running before the bring-up, asked through the guest's `status` verb. An
/// unreadable answer is the never-built case — there is no cluster to inspect before
/// the first deploy — and counts as nothing up, which is the state it describes.
fn already_up(exe: &Path, dir: &Path) -> usize {
    let said = bridge::invoke(exe, dir, bridge::STATUS).ok();
    said.and_then(|t| bridge::read(exe, &t).ok()).map_or(0, |r| r.containers_up)
}

/// The fleet THIS RUN brought up, taken down on EVERY path out of [`super::bridge::run`] —
/// the happy one, the unreadable-record one, and every `?` in between. A leaked fleet is
/// not merely untidy: the server publishes 8000, so the next `cloud` run fails to bind
/// and the report blames the fleet it never started.
pub(super) struct Fleet {
    exe: PathBuf,
    dir: PathBuf,
}

impl Fleet {
    /// Registering is part of taking responsibility, so it happens here rather than at
    /// the call site: a `Fleet` that exists is a fleet somebody has to take down, and a
    /// signal is the one path out of this process that skips `Drop` (S-54).
    fn new(exe: PathBuf, dir: PathBuf) -> Self {
        watch(&exe, &dir);
        Fleet { exe, dir }
    }
}

impl Drop for Fleet {
    fn drop(&mut self) {
        down(&self.exe, &self.dir);
        forget(&self.exe, &self.dir);
    }
}

/// `netbridge <dir> --down`: best effort, and LOUD when it fails — a fleet still running
/// after the run is a fact the next invocation will discover the hard way. Shared with the
/// signal path below, which runs the same command when a signal ends the run instead.
///
/// The guest's own `--down` rather than a docker call from here, because `simlab` links
/// nothing docker-shaped and the cluster's names are the bridge's knowledge.
pub(super) fn down(exe: &Path, dir: &Path) {
    let out = Command::new(exe).arg(dir).arg("--down").output();
    let failed = match &out {
        Ok(o) if o.status.success() => return,
        Ok(o) => String::from_utf8_lossy(&o.stderr).trim().to_string(),
        Err(e) => e.to_string(),
    };
    let exe = exe.display();
    crate::journal::say(format!("warning: the fleet may still be running: {exe} --down: {failed}"));
}

#[cfg(unix)]
mod unix {
    use super::down;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, MutexGuard, Once};
    use std::time::Duration;

    /// How often the watcher looks for a signal it cannot act on where it arrives.
    const POLL: Duration = Duration::from_millis(100);

    /// The conventional shell status for "killed by SIGINT" (128 + 2). The run did not
    /// finish, so a 0 would tell a script the opposite of what happened.
    const INTERRUPTED: i32 = 130;

    static CANCELLED: AtomicBool = AtomicBool::new(false);
    static ARMED: Once = Once::new();
    /// The fleets this process brought up and has not taken down: (bridge exe, stage dir).
    static FLEETS: Mutex<Vec<(PathBuf, PathBuf)>> = Mutex::new(Vec::new());

    /// A poisoned lock still holds the fleet list, and dropping a fleet on the floor
    /// because another thread panicked is the leak this module exists to prevent.
    fn fleets() -> MutexGuard<'static, Vec<(PathBuf, PathBuf)>> {
        FLEETS.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Take responsibility for a fleet until [`forget`], and arm the handler once.
    pub(in super::super) fn watch(exe: &Path, dir: &Path) {
        fleets().push((exe.to_path_buf(), dir.to_path_buf()));
        ARMED.call_once(arm);
    }

    /// The guard took it down itself; nothing left to do on a signal.
    pub(in super::super) fn forget(exe: &Path, dir: &Path) {
        fleets().retain(|(e, d)| e != exe || d != dir);
    }

    /// Take down every fleet this process brought up and still holds. A desktop quit runs neither
    /// `Drop` nor a signal handler, so it calls this where the CLI relies on Ctrl-C; a leaked
    /// fleet holds port 8000. A fleet the Deploy panel's `up` started is not registered and stays
    /// up. The list is emptied
    /// first and the lock dropped before any `down` runs, because a `down` takes minutes and
    /// a guard dropping on another thread must not wait behind it. A second call finds
    /// nothing, so a signal and a quit cannot take one fleet down twice.
    pub fn release() {
        let held: Vec<_> = fleets().drain(..).collect();
        for (exe, dir) in held {
            down(&exe, &dir);
        }
    }

    fn arm() {
        unsafe {
            libc::signal(libc::SIGINT, on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t);
            libc::signal(libc::SIGTERM, on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t);
        }
        std::thread::spawn(watcher);
    }

    /// One relaxed store and nothing else — no allocation, no lock, no fork.
    extern "C" fn on_signal(_sig: libc::c_int) {
        CANCELLED.store(true, Ordering::Relaxed);
    }

    fn watcher() -> ! {
        loop {
            std::thread::sleep(POLL);
            if CANCELLED.load(Ordering::Relaxed) {
                release();
                std::process::exit(INTERRUPTED);
            }
        }
    }
}
