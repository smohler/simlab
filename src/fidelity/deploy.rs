//! The fleet's lifecycle as four explicit verbs (S-105b), instead of one atomic run.
//!
//! `--fidelity cloud` brings a fleet up, runs the engine over it, and takes it down from
//! a drop guard ([`super::teardown::Fleet`]). That is right for a measurement and wrong for
//! a deployment: there is nothing left afterwards to inspect, reuse, or compare a changed
//! parameter against. S-113(b) ("a baked parameter change requires a rebuild, never a
//! silent relaunch") and S-106's deploy tab both need a fleet that outlives the command
//! that started it.
//!
//! So these verbs deliberately construct NO guard. `up` leaves the fleet running and the
//! caller owes a `down` — which is the whole point, and the reason `down` is a verb here
//! rather than only a `Drop`.
//!
//! The fleet is a per-host singleton (one Floci, one EKS cluster `simlab`, driven by the
//! guest's `cluster` module), so `status` and `down` need no staged files to find it. They are
//! staged anyway: the guest's positional form is `netbridge <dir> <verb>`, and one
//! invocation shape is cheaper than two. `containers_up` in the guest's record counts Ready
//! DEVICES now (several share a pod), which is why every line below says "devices".

use crate::demand::DemandEvent;
use crate::protocol::FacilitySpec;
use super::bridge::{self, Record};

/// The four verbs, in lifecycle order — which is also the order the error lists them.
pub const VERBS: [&str; 4] = ["build", "up", "status", "down"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Build,
    Up,
    Status,
    Down,
}

impl Verb {
    pub fn name(self) -> &'static str {
        VERBS[self as usize]
    }

    /// The guest flag this verb spawns. `Up` is `--docker`, the flag that predates the
    /// lifecycle: the bring-up it names is unchanged, only unguarded.
    fn flag(self) -> &'static str {
        match self {
            Verb::Build => "--build",
            Verb::Up => bridge::UP,
            Verb::Status => bridge::STATUS,
            Verb::Down => "--down",
        }
    }
}

/// Refused by name, the same rule [`super::parse`] follows: a mistyped verb that fell
/// back to any of the four would either destroy a running fleet or silently not act.
pub fn parse(s: &str) -> Result<Verb, String> {
    match s {
        "build" => Ok(Verb::Build),
        "up" => Ok(Verb::Up),
        "status" => Ok(Verb::Status),
        "down" => Ok(Verb::Down),
        _ => Err(format!("unknown deploy verb '{s}'; valid verbs: {}", VERBS.join(", "))),
    }
}

/// Run one verb and return the line to print. No `Fleet` guard — see the module doc.
pub fn run(verb: Verb, events: &[DemandEvent], spec: &FacilitySpec) -> Result<String, String> {
    perform(verb, events, spec).map(|(_, said)| said)
}

/// The same verb, with the guest's own record beside the line. Split out at S-106a for the
/// web route: a caller that needs `containers_up` as a NUMBER must not read it back out of
/// the sentence, and a parser in the presentation layer is business logic there.
pub fn perform(
    verb: Verb,
    events: &[DemandEvent],
    spec: &FacilitySpec,
) -> Result<(Record, String), String> {
    // The policy is resolved BEFORE anything is staged or built (S-104a): an unknown
    // scheduler name would otherwise reach `from_name`'s silent fallback, and a
    // fleet built under one policy's name running another's is unfalsifiable afterwards.
    super::policy(spec)?;
    let exe = bridge::resolve("--deploy (the Deploy sheet)")?;
    let dir = bridge::stage(events, spec)?;
    // Said LAST of the fast steps (S-174): everything above refuses in milliseconds, so a
    // verb that never reaches docker announces nothing — S-170's ordering rule.
    if let Some(line) = announcement(verb, spec.bpa_num * spec.ipb_num) {
        crate::journal::say(line);
    }
    let record = bridge::read(&exe, &bridge::invoke(&exe, &dir, verb.flag())?)?;
    let said = describe(verb, &record);
    Ok((record, said))
}

/// What a verb says BEFORE it blocks, or `None` for one that answers immediately (S-174).
///
/// `Up` and `Build` are the minutes-long pair: `up` is the image build plus the cluster
/// bring-up and its Ready wait (35 s for 10 devices with the image cached, measured on the
/// Kubernetes fleet), and `build` is that image build without the start, which is minutes
/// from cold. The
/// ticket called `build` fast; it is the slowest of the four. `Status` and `Down` answer in under
/// a second, and a caveat on those is how readers learn to skip caveats.
///
/// The run's progress sink is deliberately NOT armed. A deploy is not a run, so a
/// `Phase::Deploying` published here would never become `Running` and a poller waiting for the
/// walk would wait forever. It does not need to be: since S-171 a said line is readable over
/// `GET /api/console`, so this reaches a web view without inventing a phase.
///
/// Returned rather than printed, for [`super::report::Silence::note`]'s reason — the sentence is
/// the behaviour, so a test asserts the sentence.
fn announcement(verb: Verb, devices: usize) -> Option<String> {
    match verb {
        Verb::Build => Some(format!(
            "fleet: building the fleet image for {devices} devices; nothing will be running \
             afterwards, and a cold build takes minutes"
        )),
        Verb::Up => Some(format!(
            "fleet: bringing up {devices} devices on a local Kubernetes cluster; a cold start \
             builds the image first (minutes), and they are left running until something asks \
             for `down`"
        )),
        Verb::Status | Verb::Down => None,
    }
}

/// What each verb has to say for itself. `Build` and `Down` have no count to report —
/// nothing is running either before or after — so they report what state the fleet is
/// now in rather than a zero that reads like a failed bring-up.
fn describe(verb: Verb, record: &Record) -> String {
    match verb {
        Verb::Build => "Fleet images built; nothing is running yet".to_string(),
        Verb::Up => format!("Fleet: {} devices up in {:.1}s of REAL time",
                            record.containers_up, record.startup_secs),
        Verb::Status => format!("Fleet: {} devices up", record.containers_up),
        Verb::Down => "Fleet down; every run's stamps and logs are archived under target/fleet/archive/<workflow>"
            .to_string(),
    }
}

#[cfg(test)]
#[path = "deploytests.rs"]
mod deploytests;
