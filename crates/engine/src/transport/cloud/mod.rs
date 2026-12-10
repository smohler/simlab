//! `Cloud`: one host `Operation` becomes one task for one container, over the wire
//! contract net already has, and the container's own report becomes the `Completion`.
//!
//! THE CONTRACT, not invented here: `POST {server}/tasks/submit/batch` with a JSON ARRAY of
//! `shared::communication::task_queue::TaskAssignment`, taken from `shared` rather than
//! restated so the two halves cannot drift. simtile is the orchestrator now (S-27, S-28) —
//! the only place in `src/` that speaks HTTP. The ARRAY is S-181's: behavior 2's input is a
//! LIST, and per-operation POSTs to `/tasks/submit` are how the list never got there. The
//! queue still serves that path for net's own clients; this host no longer posts to it.
//!
//! net has TWO task types both called `TaskAssignment`, on two disjoint paths, and this host
//! used the wrong one until S-115. `POST /tasks` takes
//! `shared::traits::task_communication::TaskAssignment` and hands the task to `TaskHandler` — a
//! PUSH the polling containers cannot see, because `GET /tasks/poll` reads the QUEUE and nothing
//! else ever put anything in it. Hence the alias `QueuedTask`: the use site says which it is.
//!
//! Two calls, not one (both in `http.rs`): `post_batch` (S-36, S-181) returns as soon as
//! the queue has the round, and each answer comes back through `poll` — one `GET /tasks/{id}/status`, polling because an
//! inbound endpoint would put a server in `src/`. The LOOP over those polls is
//! `cloudport.rs`'s `next_completion`, over every outstanding task at once (S-97). A silent
//! device is that device REFUSING (S-39, S-98) and a refusing one always was (S-62): neither
//! ends the run. A broken wire does, because it accuses no instrument.
//!
//! The conversions live next door in `stamps.rs` (device stamps to simulated minutes, traits to
//! operation names) so neither file passes the length limit. A `Completion`'s timing is the
//! FLEET's; disagreeing with the host's calendar IS the measurement.
//!
//! Two fields the host owns and the fleet must not re-decide:
//!
//! - `device_id` is `identity::device_id(op.node)` — the host chose the instrument
//!   through its 30 schedulers, so the queue is told which device, never asked.
//! - `payload` carries the durations in simulated minutes. The container executes for
//!   the time it is TOLD (S-38); net's own timing is not consulted.
//!
//! The queue type has no `priority`, and the host's ordering still IS the schedule: the
//! per-device queue is a `Vec` pushed at submit and read at index 0 on poll
//! (`shared::communication::task_queue::in_memory`), so submission order — within a round and
//! across rounds — is the order the device sees, and nothing re-ranks.
//!
//! Blocking `reqwest`, not async: `engine::run` is a synchronous loop, and an async client
//! would need a runtime here to be awaited from a sync caller anyway.

use self::stamps::real_cost;
use super::{Operation, progress};
use crate::graph::Graph;
use crate::paths::Busy;
use chrono::{DateTime, Utc};
use std::time::Duration;

/// Where a ROUND of tasks is QUEUED for devices to poll (S-181), restated because `shared`
/// exports the body type but not the route. Answers 202, not 200.
///
/// The body is a JSON array of the same `QueuedTask` that `/tasks/submit` takes one of. A round
/// of one is an array of one: this is the host's ONLY submission path, so nothing can quietly
/// fall back to the per-operation shape.
pub const BATCH_PATH: &str = "/tasks/submit/batch";

/// The prefix `get_task_status` reads under: `GET {server}/tasks/{id}/status`.
pub const TASKS_PATH: &str = "/tasks";

/// What `get_task_status` appends: `GET {server}/tasks/{id}/status`.
pub const STATUS_PATH: &str = "/status";

/// One real millisecond per simulated minute — `--time-factor`'s default, restated
/// because `cli::args` is a child of `main.rs` and not in the library.
const UNSCALED: f64 = 1.0;

/// How often to ask. Short enough that a sub-second operation is not rounded up to
/// the poll, long enough that a 216-device fleet is not answering a status storm.
/// ponytail: fixed interval, no backoff — add one when a run is long enough to care.
const POLL: Duration = Duration::from_millis(20);

/// How long past an operation's OWN real duration the host keeps asking before calling
/// the device lost (S-39). Generous, because the alternative to waiting is aborting a
/// run: a container that is merely slow to be scheduled must not be declared dead.
const DEFAULT_PATIENCE: Duration = Duration::from_secs(30);

/// The cloud transport, and a `Devices` since S-41c — the port itself, plus the
/// latch that lets an infallible `dispatch` sit over two fallible halves, lives next
/// door in `cloudport.rs`.
/// The settings a `Cloud` is built with and a caller then adjusts (`since`, `patience`,
/// `ranked_by`), kept as one type so `Cloud` stays cohesive.
struct Tuning {
    /// Wall-clock instant that IS simulated minute 0. The fleet stamps RFC3339, so
    /// a device report only becomes a simulated minute against an origin.
    epoch: DateTime<Utc>,
    /// Real milliseconds per simulated minute — the same one conversion `Real`
    /// applies, so a `cloud` timing and a `local` timing are the same quantity.
    time_factor: f64,
    /// Patience ON TOP OF the operation's own real duration.
    grace: Duration,
    /// Who is ORDERING tasks right now (S-157), asked per submission rather than fixed at
    /// construction: a running fleet's policy can be switched, and the row has to say which
    /// one chose this operation's device and its place in the queue. `None` leaves the column
    /// unset, which is what a run driven by one of the 30 fixed policies directly does.
    ranked_by: Option<std::sync::Arc<crate::scheduler::Switching>>,
}

/// What a run counts, read back by the report.
struct Stats {
    /// How many tasks reached the wire (an unknown node never posts).
    submitted: usize,
}

pub struct Cloud {
    server: String,
    workflow: String,
    /// Per node, the traits of the instrument there — not the resolved operation NAME,
    /// because a Single/Long node advertises two and only the visit says which (S-126).
    /// Indexed by graph node id, which `device_id` maps to the container name.
    traits: Vec<crate::graph::NodeTraits>,
    http: reqwest::blocking::Client,
    /// WHICH RUN this is, in epoch milliseconds, on every task it posts (S-138). Fixed at
    /// construction and never again: `task_id` is `{workflow}-op{submitted}` over a counter
    /// from 0, so a second run of the same scheduler and seed mints byte-identical ids, and
    /// the store had no way to tell attempt 2's row from attempt 1's.
    ///
    /// NOT `epoch`, which is minutes younger — the fleet's bring-up sits between the two,
    /// and reusing the origin as the run id would either date the run before it started or
    /// charge the bring-up to the simulation. Read `attempt` for identity, `epoch` for time.
    attempt: i64,
    /// What the host BELIEVES the fleet's calendar to be: booked from the stamps
    /// devices report, and what the 30 schedulers rank on. Its disagreement with
    /// the fleet is the payoff measurement, not an error (S-41c).
    busy: Busy,
    /// What the caller sets after `new`: the origin, the scale, the patience and the policy.
    tuning: Tuning,
    /// What the run counts: tasks put on the wire, and the time spent talking to each device.
    stats: Stats,
    /// The first wire error (latched; set means the run is over) and the last refusal
    /// (`cloudport.rs`).
    latch: wire::Latch,
    /// Tasks on the wire with no answer yet, and the tickets naming them (S-97). A SET, not
    /// one slot: `submit` never waits, so the fleet works on as many as the schedulers hand
    /// over. Kept in `cloudport.rs` with the methods that drive it.
    wire: wire::Wire,
    /// The round built and not yet posted (S-181), flushed by `cloudport.rs`.
    outbox: wire::Outbox,
}

impl Cloud {
    /// `graph` fixes the node -> traits table once, so `submit` needs nothing but the
    /// `Operation` the walk already builds.
    ///
    /// Arming the progress sink here rather than in `fidelity` is what makes a live view
    /// unmissable (S-164): constructing this transport IS a cloud run, and there is no second
    /// entry point where somebody could add one and forget.
    pub fn new(server: impl Into<String>, workflow: impl Into<String>, graph: &Graph) -> Self {
        progress::arm(graph);
        Self {
            server: server.into(),
            workflow: workflow.into(),
            traits: graph.nodes.iter().map(|n| n.traits).collect(),
            http: reqwest::blocking::Client::new(),
            // Minted HERE, for the reason `progress::arm` is armed here: constructing this
            // transport IS a cloud run, and there is no second entry point where somebody
            // could start one and forget to number it.
            attempt: Utc::now().timestamp_millis(),
            tuning: Tuning { epoch: Utc::now(), time_factor: UNSCALED, grace: DEFAULT_PATIENCE, ranked_by: None },
            stats: Stats { submitted: 0 },
            busy: Busy::new(graph.nodes.len()),
            latch: wire::Latch::default(),
            wire: wire::Wire::default(),
            outbox: wire::Outbox::default(),
        }
    }

    /// Name the policy on every task this transport posts (S-157). The engine ranks with the
    /// same value, so the column says who ordered the task and not who was deployed.
    pub fn ranked_by(mut self, policy: std::sync::Arc<crate::scheduler::Switching>) -> Self {
        self.tuning.ranked_by = Some(policy);
        self
    }

    /// Shorten the wait for a test that has to observe the timeout, or lengthen it for
    /// a fleet that is slow to schedule containers.
    pub fn patience(mut self, grace: Duration) -> Self {
        self.tuning.grace = grace;
        self
    }

    /// How long the host waits for THIS operation: its own real duration plus `grace`.
    /// Per-operation, so a long incubation is not declared lost for taking as long as it
    /// was told to (S-39).
    pub(super) fn patience_for(&self, op: Operation) -> Duration {
        self.tuning.grace + real_cost(op, self.tuning.time_factor)
    }

    /// Pin the origin and the scale. Construction reads the wall clock, which no
    /// test can predict; the run's real epoch is whenever `engine::run` starts.
    pub fn since(mut self, epoch: DateTime<Utc>, time_factor: f64) -> Self {
        self.tuning.epoch = epoch;
        self.tuning.time_factor = time_factor;
        self
    }

    /// How many tasks this transport has put on the wire. The fleet report compares
    /// it against the kernel's own message count (`Record::messages`).
    pub fn submitted(&self) -> usize {
        self.stats.submitted
    }
}

#[path = "http.rs"]
mod http;
mod stamps;

#[path = "wire.rs"]
mod wire;

#[path = "cloudport.rs"]
mod port;

#[cfg(test)]
mod stub;

#[cfg(test)]
#[path = "cloudtests.rs"]
mod tests;
