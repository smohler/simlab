//! What a run returns beside its metrics: [`Run`] and the three facts about the MECHANISM
//! that `Results` cannot carry — [`Clamp`], [`Floor`], [`Performed`].
//!
//! Split out of `fidelity/mod.rs` when S-126 added the fourth and that file reached 312 of
//! 313 LOC. Pure move — the four types are verbatim, and `Performed` is the only new one.
//! `Record` stays in `bridge.rs`, where the bring-up that fills it lives.

use super::{Record, Results};
pub use crate::transport::Silence;

/// What a run returns. `Results` alone cannot carry the clamp, and an unreported
/// clamp turns "distributed is faster" into a measurement artefact — so the pair
/// travels with the metrics and `Clamp` is `None` only when nothing was dropped.
///
/// `fleet` is the mechanism's own report (S-52): `None` for every `Local` run, because
/// there is no fleet, and `Some` when this process brought one up. Facts about the
/// fleet cannot live in `Results` — `Results` describes the modelled facility, and a
/// container count is not something the facility has.
#[derive(Debug, Clone)]
pub struct Run {
    pub results: Results,
    pub clamp: Option<Clamp>,
    pub fleet: Option<Record>,
    /// The transport's idle floor, when it is larger than the work being measured
    /// (S-119). Same reason as `clamp`: unreported, it turns a poll loop into a finding.
    pub floor: Option<Floor>,
    /// Discovery cost (S-74), `Cloud` only: this run's reroute latency minus the same
    /// demand's on the same seed in-process. `None` when either side had no reroute to
    /// measure, and for every `Local` run — locally there is nothing to discover.
    pub discovery: Option<f64>,
    /// The fleet's share of the work (S-126), `Cloud` only. Same reason as `clamp`: a run
    /// whose devices performed a minority of its visits still exits 0 with plausible
    /// metrics, so the share has to travel beside them rather than be inferred.
    pub performed: Option<Performed>,
    /// How many operations nobody answered (S-146), `Cloud` only. `performed` cannot
    /// carry this: a timed-out operation ends as no visit at all, so it is absent from
    /// that denominator rather than counted against it.
    pub silence: Option<Silence>,
    /// Which policies ordered the run (S-157), `Cloud` only and `Some` only when more than
    /// one did. A run reported as "random" that spent half its span under `edf` is not a
    /// caveated measurement of random, so the switch travels with the metrics.
    pub ranked: Option<Ranked>,
}

impl Run {
    /// Everything a run says about itself BESIDE its metrics, as lines, in the order a
    /// reader scans them: the three caveats, then the mechanism's three facts.
    ///
    /// Returned rather than printed (S-171). The CLI puts these on stdout and the server
    /// hands them to [`crate::journal`] so a Logs view shows what a terminal would; one
    /// formatter is what stops the two front ends saying different bytes about one run.
    pub fn notes(&self, budget_secs: u64) -> Vec<String> {
        let mut said = self.caveats(budget_secs);
        said.extend(self.mechanism());
        said
    }

    /// The three ways a run's own numbers mislead about the run: devices that never
    /// answered, a budget that cut it short, and a poll interval coarser than the
    /// operations being timed. Silence comes FIRST because its loud form (S-146) is not a
    /// caveat on the metrics but a statement that they measure nothing, and readers scan down.
    fn caveats(&self, budget_secs: u64) -> Vec<String> {
        let clamp = self.clamp.map(|Clamp { requested, run }| {
            format!("NOTE: the {budget_secs}s time budget clamped this run to {run} of \
                     {requested} experiments")
        });
        let floor = self.floor.map(|f| {
            format!("NOTE: the fleet polls every {:.1} simulated minutes, longer than its \
                      quickest {:.1}-minute operation; idle and cycle time below are mostly \
                      transport (raise --time-factor)", f.minutes, f.shortest)
        });
        [self.silence.and_then(|s| s.note()), clamp, floor].into_iter().flatten().collect()
    }

    /// What the TRANSPORT did, as against what the facility modelled — none of it something
    /// `Results` can hold. `performed` is here for [`Run::caveats`]'s reason: every ratio in
    /// the metrics is averaged over ALL visits, so how many of them a device did is how much
    /// of the report is a measurement of the fleet at all (S-126).
    fn mechanism(&self) -> Vec<String> {
        let discovery = self.discovery.map(|cost| {
            format!("Discovery cost:  {cost:+.1} min per reroute (cloud minus the same run in-process)")
        });
        let fleet = self.fleet.as_ref().map(|f| {
            format!("Fleet: {} devices up in {:.1}s of REAL time",
                    f.containers_up, f.startup_secs)
        });
        let performed = self.performed.map(|p| {
            format!("Devices performed: {} of {} visits ({:.1}%); the rest is the host's own \
                      calendar", p.by_devices, p.visits, p.share())
        });
        [discovery, fleet, performed, self.ranked.as_ref().map(Ranked::line)]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// The policies that ordered a switched run, in order, and how far into it in real seconds
/// each switch after the first fell (S-157). Built only for a run that switched: one policy is
/// what `workflow_id` already says.
#[derive(Debug, Clone, PartialEq)]
pub struct Ranked {
    pub policies: Vec<String>,
    pub switched_after: Vec<f64>,
}

impl Ranked {
    /// `None` for a run nobody switched, which is every run before S-157 and every run whose
    /// policy file was never written.
    pub fn of(scheduler: &crate::scheduler::Switching) -> Option<Self> {
        let switches = scheduler.switches();
        (!switches.is_empty()).then(|| Ranked {
            policies: scheduler.policies(),
            switched_after: switches.iter().map(|s| s.after_secs).collect(),
        })
    }

    /// Names every policy, because naming one would be the defect: the run is as many segments
    /// as there are names, each drained clear of the last before it began.
    pub fn line(&self) -> String {
        let at: Vec<String> =
            self.switched_after.iter().map(|s| format!("{s:.1}s")).collect();
        format!(
            "Policies: {} — switched at {} into the run, each with nothing in flight",
            self.policies.join(" then "),
            at.join(", ")
        )
    }
}

/// How much of a run a device actually did: `by_devices` visits off the wire, out of the
/// `visits` the run recorded. The remainder is the host answering from its own calendar —
/// today only the trash chute, which is unbounded and holds nothing (`paths/trash.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Performed {
    pub by_devices: usize,
    pub visits: usize,
}

impl Performed {
    /// Percent of recorded visits a device performed. 0 for a run with no visits, which
    /// is honest: no device did any of nothing.
    pub fn share(&self) -> f64 {
        if self.visits == 0 { 0.0 } else { 100.0 * self.by_devices as f64 / self.visits as f64 }
    }
}

/// The fleet's poll interval, converted to the metrics' own unit, beside the shortest
/// operation it swamps. Both in simulated minutes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Floor {
    pub minutes: f64,
    pub shortest: f64,
}

/// The time budget cut the run short: `run` of `requested` experiments happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clamp {
    pub requested: usize,
    pub run: usize,
}

impl Clamp {
    /// What the wall-clock budget cost the run (S-114) — the producer this type went
    /// without, which left `--time-budget` threaded end to end and cutting nothing. `Some`
    /// only when admission stopped short, so an unclamped run prints no line.
    ///
    /// COUNTED FROM WHAT RAN, never estimated before the run. The pacing a `--time-factor`
    /// implies is a lower bound on a cloud run's wall and not a close one: a 480-minute
    /// window at factor 20 paces 9.6s and MEASURED 244.7s against a 10-device fleet, the
    /// rest being one round trip per operation. So the budget is enforced as a deadline on
    /// admission (`transport::Real::exhausted`) and reported afterwards.
    pub fn of(requested: usize, run: usize) -> Option<Self> {
        (run < requested).then_some(Self { requested, run })
    }
}

#[cfg(test)]
#[path = "reporttests.rs"]
mod tests;
