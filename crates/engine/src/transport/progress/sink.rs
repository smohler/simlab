//! The one process-wide slot [`Run`] is reached through.
//!
//! Split from `mod.rs` at S-169, behaviour-preserving: `SINK`, the five free functions and the
//! two private helpers moved here verbatim, and `mod.rs` re-exports them, so every existing
//! `progress::arm` / `progress::snapshot` call site is unchanged. The seam is the one the parent
//! module's doc already named — [`Run`] is the whole of the behaviour and owns no global; this
//! is that type reached globally — and `mod.rs` crossed 250 lines when [`Phase`] arrived.
//!
//! Nothing here is tested through the slot on purpose. Every `Cloud` in the suite arms it, so a
//! threaded runner would have each test reading another's run; `tests.rs` asserts against `Run`
//! instances, and the slot's own behaviour — that a poll during a bring-up answers — is proven
//! by a live run against a real fleet.

use super::{Operation, Run, Settled, Snapshot};
use crate::graph::Graph;
use crate::journal;
use std::sync::Mutex;

static SINK: Mutex<Option<Run>> = Mutex::new(None);

/// Start recording the WALK, discarding whatever a previous run left — including this run's own
/// bring-up, which is over by the time `Cloud::new` calls this. Every cloud run resets the slot,
/// so none can read another's numbers.
///
/// There is deliberately no `disarm`: the last snapshot of a FINISHED run is what a poller
/// arriving late should see, and clearing it at the end would answer the final poll — the one
/// reporting the run's own completion — with nothing.
pub fn arm(graph: &Graph) {
    install(Run::new(graph));
}

/// Start recording BEFORE there is anything to count: the facility is decided, the fleet is
/// coming up, and both front ends need to know that rather than read `null` for minutes (S-169).
///
/// Announces on every channel from ONE call for `Run::echo`'s reason — the sink is where a cloud
/// run's facts are published, and the terminal and the journal getting their line from the same
/// call is what stops the three drifting. `devices` is what the host ASKED for; how many answered
/// is the fleet report's to say.
pub fn deploying(graph: &Graph, devices: usize) {
    journal::say(format!(
        "fleet: bringing up {devices} devices; nothing is dispatched until they are Ready, and a \
         cold start builds the fleet image first (minutes)"
    ));
    install(Run::deploying(graph));
}

pub fn submitted(op: Operation) {
    with(|run| run.submitted(op));
}

pub fn settled(op: Operation, outcome: &Settled) {
    with(|run| run.settled(op, outcome));
}

/// The current snapshot, or `None` when no cloud run has armed one in this process.
pub fn snapshot(graph: bool) -> Option<Snapshot> {
    Some(SINK.lock().ok()?.as_ref()?.snapshot(graph))
}

fn install(run: Run) {
    if let Ok(mut sink) = SINK.lock() {
        *sink = Some(run);
    }
}

fn with(edit: impl FnOnce(&mut Run)) {
    if let Ok(mut sink) = SINK.lock()
        && let Some(run) = sink.as_mut()
    {
        edit(run);
    }
}
