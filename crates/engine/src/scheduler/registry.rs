//! Name -> scheduler factory registry. Split out of `scheduler/mod.rs` (C7):
//! that file was 423 LOC against the 250 limit, and the four dispatch tables plus
//! their 30 one-line factories are a self-contained half. Pure move — the tables,
//! the factories and `from_name` are unchanged, only relocated.
//!
//! Rebuild slice 1 (Q9): `greedy` is renamed `random`, and `greedy` and `critical`
//! became LOAD-ONLY aliases ([`ALIASES`]): a saved name still resolves, with a note
//! naming what it runs, but neither is in [`names()`], so nothing offers, ranks or
//! benches them. `critical` is merged into heft since slice 10.
//!
//! Rebuild slice 5b: every name resolves to a [`Scheduler`] for the event core. Since slice 11
//! every one of the 29 resolves to a NATIVE rule. The tables hold one factory per rule.

use super::*;

type Make = fn() -> Box<dyn Scheduler>;

type SchedulerTable = &'static [(&'static str, Make)];

const BASIC_SCHEDULERS: SchedulerTable = &[
    ("random", random_native),
    ("fcfs", fcfs_native),
    ("lcfs", lcfs_native),
    ("balanced", balanced_native),
    ("roundrobin", roundrobin_native),
    ("shortestqueue", shortestqueue_native),
];

const PRIORITY_SCHEDULERS: SchedulerTable = &[
    ("priority", priority_native),
    ("multilevel", multilevel_native),
    ("mlfq", mlfq_native),
    ("lottery", lottery_native),
    ("stride", stride_native),
    ("cfs", cfs_native),
    ("lookahead", lookahead_native),
    ("adaptive", adaptive_native),
    ("momentum", momentum_native),
];

const TIMING_AWARE_SCHEDULERS: SchedulerTable = &[
    ("sjf", sjf_native),
    ("srtf", srtf_native),
    ("edf", edf_native),
    ("llf", llf_native),
    ("rms", rms_native),
    ("dms", dms_native),
    ("ljf", ljf_native),
    ("lrtf", lrtf_native),
    ("hrrn", hrrn_native),
    ("wfq", wfq_native),
    ("coffman", coffman_native),
];

const ADVANCED_SCHEDULERS: SchedulerTable = &[
    ("mct", mct_native),
    ("heft", heft_native),
    ("benchaware", benchaware_native),
];

/// Load-only names: `(alias, factory, note)`. Resolved after the tables, never listed.
const ALIASES: &[(&str, Make, &str)] = &[
    ("greedy", random_native, "`greedy` is now named `random`; running random"),
    (
        "critical",
        heft_native,
        "`critical` is now merged into `heft` (its longest-remaining-path-first intent is HEFT's upward rank); running heft",
    ),
];

fn match_basic_scheduler(name: &str) -> Option<Box<dyn Scheduler>> {
    lookup_scheduler(name, BASIC_SCHEDULERS)
}

fn match_priority_scheduler(name: &str) -> Option<Box<dyn Scheduler>> {
    lookup_scheduler(name, PRIORITY_SCHEDULERS)
}

fn match_timing_aware_scheduler(name: &str) -> Option<Box<dyn Scheduler>> {
    lookup_scheduler(name, TIMING_AWARE_SCHEDULERS)
}

fn match_advanced_scheduler(name: &str) -> Option<Box<dyn Scheduler>> {
    lookup_scheduler(name, ADVANCED_SCHEDULERS)
}

fn lookup_scheduler(name: &str, table: SchedulerTable) -> Option<Box<dyn Scheduler>> {
    table.iter().find(|(n, _)| *n == name).map(|&(_, make)| make())
}

fn random_native() -> Box<dyn Scheduler> {
    Box::new(Random)
}

fn fcfs_native() -> Box<dyn Scheduler> {
    Box::new(Fcfs)
}

fn edf_native() -> Box<dyn Scheduler> {
    Box::new(edf())
}

fn dms_native() -> Box<dyn Scheduler> {
    Box::new(dms())
}

fn rms_native() -> Box<dyn Scheduler> {
    Box::new(rms())
}

fn llf_native() -> Box<dyn Scheduler> {
    Box::new(Llf)
}

fn lcfs_native() -> Box<dyn Scheduler> {
    Box::new(Lcfs)
}

fn balanced_native() -> Box<dyn Scheduler> {
    Box::new(balanced())
}

fn roundrobin_native() -> Box<dyn Scheduler> {
    Box::new(RoundRobin)
}

fn shortestqueue_native() -> Box<dyn Scheduler> {
    Box::new(shortestqueue())
}

fn priority_native() -> Box<dyn Scheduler> {
    Box::new(priority())
}

fn multilevel_native() -> Box<dyn Scheduler> {
    Box::new(Multilevel)
}

fn mlfq_native() -> Box<dyn Scheduler> {
    Box::new(Mlfq)
}

fn lottery_native() -> Box<dyn Scheduler> {
    Box::new(Lottery)
}

fn stride_native() -> Box<dyn Scheduler> {
    Box::new(Stride)
}

fn cfs_native() -> Box<dyn Scheduler> {
    Box::new(Cfs)
}

fn lookahead_native() -> Box<dyn Scheduler> {
    Box::new(Lookahead)
}

fn adaptive_native() -> Box<dyn Scheduler> {
    Box::new(Adaptive)
}

fn momentum_native() -> Box<dyn Scheduler> {
    Box::new(Momentum)
}

fn mct_native() -> Box<dyn Scheduler> {
    Box::new(mct())
}

fn heft_native() -> Box<dyn Scheduler> {
    Box::new(Heft)
}

fn benchaware_native() -> Box<dyn Scheduler> {
    Box::new(benchaware())
}

fn sjf_native() -> Box<dyn Scheduler> {
    Box::new(sjf())
}

fn srtf_native() -> Box<dyn Scheduler> {
    Box::new(srtf())
}

fn ljf_native() -> Box<dyn Scheduler> {
    Box::new(ljf())
}

fn lrtf_native() -> Box<dyn Scheduler> {
    Box::new(lrtf())
}

fn hrrn_native() -> Box<dyn Scheduler> {
    Box::new(hrrn())
}

fn wfq_native() -> Box<dyn Scheduler> {
    Box::new(Wfq)
}

fn coffman_native() -> Box<dyn Scheduler> {
    Box::new(Coffman)
}

/// Create a scheduler instance from a name string.
///
/// Valid names: `names()`, plus the load-only aliases. Default (for unrecognized
/// names): the default rule, fcfs — kept because ~15 call sites want an infallible
/// constructor. Anything taking a name from a HUMAN should use `try_from_name`, or
/// a typo runs fcfs under the wrong label.
pub fn from_name(name: &str) -> Box<dyn Scheduler> {
    try_from_name(name).unwrap_or_else(|_| Box::new(Fcfs))
}

/// Every scheduler name, in table order: basic, priority, timing-aware, advanced.
/// Generated from the tables `from_name` dispatches on, so it cannot drift from
/// what is actually reachable. The load-only aliases are not names.
pub fn names() -> Vec<&'static str> {
    [BASIC_SCHEDULERS, PRIORITY_SCHEDULERS, TIMING_AWARE_SCHEDULERS, ADVANCED_SCHEDULERS]
        .iter()
        .flat_map(|t| t.iter().map(|(n, _)| *n))
        .collect()
}

/// `from_name` without the silent fallback. A typo'd name is an error naming the
/// valid set, which is what a `--scheduler` flag needs: `from_name` falls back to
/// fcfs, so asking for `edf` by a typo would run fcfs with no diagnostic at all. An
/// alias resolves with its note.
pub fn try_from_name(name: &str) -> Result<Box<dyn Scheduler>, String> {
    match_basic_scheduler(name)
        .or_else(|| match_priority_scheduler(name))
        .or_else(|| match_timing_aware_scheduler(name))
        .or_else(|| match_advanced_scheduler(name))
        .or_else(|| match_alias(name))
        .ok_or_else(|| format!("unknown scheduler '{name}'; valid: {}", names().join(", ")))
}

/// An alias's factory, after saying (once per alias per process, so a sweep over a
/// saved params.json does not repeat it per run) what it runs.
fn match_alias(name: &str) -> Option<Box<dyn Scheduler>> {
    static SAID: std::sync::Mutex<Vec<&str>> = std::sync::Mutex::new(Vec::new());
    let (alias, rule, note) = ALIASES.iter().find(|(a, ..)| *a == name)?;
    let mut said = SAID.lock().expect("the alias notes");
    if !said.contains(alias) {
        said.push(*alias);
        crate::journal::say(format!("NOTE: {note}."));
    }
    Some(rule())
}

#[cfg(test)]
#[path = "registrytests.rs"]
mod tests;
