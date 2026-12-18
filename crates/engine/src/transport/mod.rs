//! The vocabulary of one device visit — what is asked for ([`Operation`]), what came back
//! ([`Completion`], [`Settled`]), and the receipt between them ([`Ticket`]) — plus the
//! [`Devices`] port that carries them. Naming the halves is what lets a transport cost real
//! time without the walk knowing which one it holds.
//!
//! Composing submit and complete is `wait/`, not here: [`settle`] for one operation,
//! [`collect`] for a batch.

use crate::paths::Busy;
use rand::RngCore;

/// One device visit, as requested. Field-for-field the arguments `visit` takes,
/// minus the calendar itself: the calendar is state a transport owns, not part
/// of what is being asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Operation {
    /// Graph node index of the instrument to use.
    pub node: usize,
    /// Where the travel to `node` STARTS (S-165), so `transit` names an edge instead of
    /// being a bare magnitude. Equal to `node` whenever `transit` is 0.0 — a converge whose
    /// group is already at the target, a retrieval that revisits its own slot, a disposal
    /// the model charges nothing for — which makes the identity
    /// `transit == graph.edge_weight(from, node)` hold for EVERY operation.
    ///
    /// It exists for the live view: an operation cannot carry a dot (`multi_op` submits one
    /// for a whole converging group), so a trail joining an experiment's visits in stamped
    /// order draws segments no single plate travelled. An edge does not need a dot to be true.
    /// Host-side only, deliberately off the wire: a device acts on where it must work, not on
    /// where the work came from.
    pub from: usize,
    /// Travel time to `node` from wherever the dot is now. Zero for a converge,
    /// where the group has already been synchronised at the target.
    pub transit: f64,
    /// Processing time once the instrument is held. Already drawn by the caller:
    /// `NodeTraits::sample_processing_time` consumes the experiment's rng, and
    /// moving that draw across the port would change every recorded baseline.
    pub duration: f64,
    /// The dot cannot start before this. Its own timeline, not the node's — the
    /// node's availability is the transport's business.
    pub earliest_start: f64,
    /// Which experiment asked (S-102c). Carried on the operation rather than
    /// announced to the transport once per phase: submission happens to be
    /// sequential today, so ambient state would be right today and mislabel a row
    /// the day it is not — and a mislabelled row is a wrong measurement, silently.
    /// `Local` ignores it; `Cloud` puts it on the wire so the stamps table can be
    /// grouped by experiment.
    pub experiment: usize,
    /// Is this visit the experiment's MEASUREMENT? (S-126) A Single/Long instrument is
    /// the facility's measurement device *and* its incubator (`graph/traits.rs:180`), so
    /// the traits cannot tell the two apart and only the walk phase can — which is why
    /// the fleet's op mix carried `read` for both and `incubate` never once.
    ///
    /// True at exactly one site, `endpoints::measure_dot`. `Local` ignores it; `Cloud`
    /// spends it in `stamps::operation_name` and nowhere else, so no timing depends on it.
    pub measuring: bool,
}

/// What the visit cost. Exactly `visit`'s return tuple, named: `arrival` is when
/// the dot reached the node, `departure` when it left, and `idle` the part of
/// that span spent waiting rather than being processed.
///
/// `departure - arrival` is NOT `duration`: it includes `idle`, which is why
/// execution efficiency can be read off these three numbers alone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Completion {
    pub arrival: f64,
    pub departure: f64,
    pub idle: f64,
}

/// A submitted operation's receipt (S-89). Opaque to the walk; ordered so a transport
/// can break same-instant ties by submission order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ticket(pub u64);

/// What a settled operation means to the walk: work with stamps, or a device that
/// REFUSED the task (S-62). A refusal is not an error — `fail_rate` is what asked the
/// fleet for it — so the host books downtime and reroutes. A wire error still ends the
/// run. Moved up from `stamps.rs` at S-89 unchanged: `next_completion` returns it, so it
/// is port vocabulary now rather than one transport's internal reading.
#[derive(Debug, Clone)]
pub enum Settled {
    Done(Completion),
    Refused(String),
}

impl Completion {
    /// A completion from its `(arrival, departure, idle)` stamps.
    pub fn from_tuple((arrival, departure, idle): (f64, f64, f64)) -> Self {
        Self { arrival, departure, idle }
    }

    pub fn as_tuple(&self) -> (f64, f64, f64) {
        (self.arrival, self.departure, self.idle)
    }
}

/// The one seam between the walk and whatever performs its visits.
///
/// Two methods rather than one because `submit` HOLDS the instrument for `duration` and
/// `peek` does not, and `calendar.rs` is where that contract lives. The line between them is
/// CAPACITY, not how many dots a visit carries: a `MultiSample` liquid handler serving a
/// whole group is still held for the group's duration, and so is a single-sample incubator
/// serving one dot. Only a `Trash` chute is unbounded, and it is the sole `peek` caller left
/// in the walk (S-139) — every other site dispatched the day it turned out that peeking let
/// seven dots hold one instrument at once.
///
/// `peek` takes `&mut self` even though `Busy::peek` needs only `&Busy`: a
/// transport that answers over a wire pays a round trip to answer at all, and
/// counting that message is a mutation. Taking `&self` here would force every
/// such implementation into interior mutability.
///
/// Object-safe on purpose — S-07 threads this as `&mut dyn Devices` through the
/// walk, so the choice of transport is one construction site, not a type
/// parameter on every function between here and `engine`.
pub trait Devices {
    /// Hand the operation over and take a receipt. The instrument is reserved HERE, not
    /// at completion, or a second dot could hold a node the first is booked on.
    fn submit(&mut self, op: Operation) -> Ticket;

    /// Whichever outstanding operation settles FIRST — not the caller's, and not
    /// submission order. `None` when nothing is outstanding.
    ///
    /// This is what makes the port an event queue rather than a function call: `Local`
    /// pops the minimum departure off a heap, `Cloud` polls the outstanding set (E4),
    /// and the walk learns what happened when it happened (E3).
    fn next_completion(&mut self) -> Option<(Ticket, Settled)>;

    /// The earliest answer that settles at or before `horizon`, in `(departure, ticket)`
    /// order, or `None` when nothing can settle by then. Never returns A while an unanswered
    /// operation U could still settle before it: `predicted_end(U) < departure(A)`, or equal
    /// with `ticket(U) < ticket(A)`. `predicted_end` is `earliest_start + transit + duration`,
    /// the least departure a device that works the told duration can report. A refusal, or a
    /// latched run's placeholder, settles at the departure the walk records for it.
    ///
    /// Added in rebuild slice 0 for the event core (slice 5), which asks "what completes
    /// before my next internal event?". Nothing calls it yet, so no run changes. A refusal
    /// can settle BEFORE its own `predicted_end`, so under a fleet that refuses the order is
    /// only as good as that bound; at `fail_rate = 0` nothing refuses and the order is exact.
    fn next_completion_by(&mut self, horizon: f64) -> Option<(Ticket, Settled)>;

    /// Report what the visit would cost without reserving anything.
    fn peek(&mut self, op: Operation) -> Completion;

    /// Did this instrument fail on this visit? The DRAW only — the response
    /// (`pick_reroute`, `record_failure`, the extra transit) stays in `paths/`,
    /// because rerouting is a policy simtile owns and a device does not.
    ///
    /// `rate` and the rng are passed IN, and `Local` draws with them exactly where
    /// `maybe_reroute` used to: a device that drew from its own generator would
    /// desync the walk's rng and move every recorded baseline. Under `cloud` the
    /// container draws instead (behavior 3), which is why paired-seed diffing is
    /// exact only at `fail_rate = 0`.
    ///
    /// `&mut dyn RngCore`, not `&mut impl Rng`, to keep the trait object-safe;
    /// `Rng` is blanket-implemented over `RngCore`, so `Local` still calls
    /// `gen_bool`.
    fn fails(&mut self, node: usize, rate: f64, rng: &mut dyn RngCore) -> bool;

    /// The instrument the last settled operation was REFUSED by, if it was — a device
    /// that reported "I failed" rather than a set of stamps (S-62). Asked immediately
    /// after settling, and cleared by the asking.
    ///
    /// A second question, not a `Completion` field, because a refusal is not a visit:
    /// no work was done, nothing may be booked, and `paths/` has to send the operation
    /// somewhere else. The response — the downtime, `pick_reroute`, the retry — stays
    /// in `paths/` exactly as it does for the pre-flight draw, so a container never
    /// picks its own alternate.
    ///
    /// Defaulted to `None`: `Local` has no fleet to hear from. Its failures are drawn
    /// pre-flight in `fails`, and the ORDER of that draw is what every recorded
    /// baseline is built on — a second failure channel there would move all of them.
    fn refused(&mut self) -> Option<usize> {
        None
    }

    /// Take an instrument out of service over `[from, until)`. simtile's response
    /// to a failure, but expressed through the port: booking downtime is a
    /// reservation, and reservations are what a transport owns.
    fn mark_down(&mut self, node: usize, from: f64, until: f64);

    /// The reservation calendar, read-only. Not a leak: 30 schedulers rank on
    /// `free_at` and `engine/runner/occupancy.rs` reports off the stamps, and
    /// *asking when a node is free* is not *visiting it*. Under `cloud` this
    /// becomes the host's PREDICTION of the fleet rather than the truth, which is
    /// exactly the quantity the payoff measurement (S-73..S-75) is about.
    fn calendar(&self) -> &Busy;

    /// The transport's state, owned, for a snapshot of the run (`engine::core::snapshot`, issue
    /// #79): the calendar and every answer still due. `None` by default, which refuses the
    /// snapshot: only `Local`, whose answers are all known at submission, can be copied.
    fn reservations(&self) -> Option<Reservations> {
        None
    }
}

mod clock;
/// Every cloud-only file (the transport, its port impl, wire bookkeeping, latency ledger,
/// stamp conversions, the stub queue and their tests) moved under `cloud/` in rebuild
/// slice 0, behaviour-preserving, to free room in this folder. Paths outside are unchanged.
#[cfg(feature = "cloud")]
mod cloud;
mod identity;
mod local;
pub mod progress;
mod silence;
mod wait;

pub use clock::{Clock, Virtual};
#[cfg(feature = "cloud")]
pub use cloud::{Cloud, TASKS_PATH};
pub use identity::{DEVICE_PREFIX, device_id, node_index};
#[cfg(not(target_arch = "wasm32"))]
pub use clock::Real;
pub use local::{Local, Reservations};
pub use silence::Silence;
pub use wait::{non_visit, settle};

#[cfg(test)]
mod clocktests;
#[cfg(test)]
mod tests;
