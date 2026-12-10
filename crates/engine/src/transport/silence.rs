//! [`Silence`]: how many operations no device answered (S-146), and the sentence that says so.
//!
//! Moved from `fidelity/report.rs` (crates phase 1, behaviour-preserving) because the cloud
//! transport's tests use it and a transport must not depend on the host's `fidelity`. `fidelity`
//! re-exports it, so `fidelity::Silence` and `report::Silence` still resolve.

/// The loud form's prefix. Deliberately not `NOTE:` — a run whose devices answered a
/// minority of its operations is not a caveated measurement, it is a different object.
const MAJORITY_LEAD: &str = "NOT A FLEET MEASUREMENT";

/// Said in the past tense and without a remedy, because there is nothing the reader can
/// re-read to recover the run: the work happened nowhere.
const MAJORITY_TAIL: &str = "no device answered within its patience, so each was treated \
    as a refusal and rerouted or dropped — nothing below measures the fleet";

const SOME_LEAD: &str = "NOTE";

/// Names the metric a silent device contaminates. `Rerouted` cannot distinguish a device
/// that failed because `fail_rate` told it to from one that never replied.
const SOME_TAIL: &str = "the host stopped waiting and treated each as a refusal, so the \
    reroutes below include devices that were only silent";

/// How many operations no device answered (S-146): `timed_out` of the `submitted` tasks
/// hit the host's patience, and the host answered them itself.
///
/// The ticket's own account of the mechanism is out of date and this type is where the
/// correction lives: a patience timeout is NOT recorded as work done on the host's
/// predicted schedule. `Wire::expired` makes it a `Settled::Refused` (S-98), which the
/// walk answers with downtime and a reroute, and after `MAX_ATTEMPTS` refusals the
/// operation is recorded as having happened nowhere. What the run reports either way is a
/// facility full of failing instruments — exit 0, plausible metrics, no mention that
/// nobody was listening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Silence {
    pub timed_out: usize,
    pub submitted: usize,
}

impl Silence {
    /// More operations given up on than answered. The line between "some devices were
    /// slow" and "this is not a measurement of a fleet".
    pub fn majority(&self) -> bool {
        self.timed_out * 2 > self.submitted
    }

    /// The summary's line, `None` when every task got an answer. Returned rather than
    /// printed so a test can assert the sentence: a silent fleet exits 0 either way, so
    /// the exit status is not the thing to assert on.
    pub fn note(&self) -> Option<String> {
        let (lead, tail) = match self.majority() {
            true => (MAJORITY_LEAD, MAJORITY_TAIL),
            false => (SOME_LEAD, SOME_TAIL),
        };
        (self.timed_out > 0).then(|| {
            format!("{lead}: {} of {} operations timed out; {tail}", self.timed_out, self.submitted)
        })
    }
}
