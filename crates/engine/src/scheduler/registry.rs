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
//! `planned:<rule>` (any name above, e.g. `planned:srtf`) plans the day with that rule and
//! follows the timetable (`planned/`); `replanned:<rule>` also plans the rest of the day again
//! with it at each failure. Each is a form, not a name, so `names()` does not list it.
//!
//! Rebuild slice 5b: every name resolves to a [`Scheduler`] for the event core. Since slice 11
//! every one resolves to a NATIVE rule. The tables hold one factory per rule, written in place
//! as a closure since the priced rules were added (the 29 named `*_native` functions they
//! replaced each built the same value; behaviour-preserving).

use super::*;

type Make = fn() -> Box<dyn Scheduler>;

type SchedulerTable = &'static [(&'static str, Make)];

const BASIC_SCHEDULERS: SchedulerTable = &[
    ("random", || Box::new(Random)),
    ("fcfs", || Box::new(Fcfs)),
    ("lcfs", || Box::new(Lcfs)),
    ("balanced", || Box::new(balanced())),
    ("roundrobin", || Box::new(RoundRobin)),
    ("shortestqueue", || Box::new(shortestqueue())),
];

const PRIORITY_SCHEDULERS: SchedulerTable = &[
    ("priority", || Box::new(priority())),
    ("multilevel", || Box::new(Multilevel)),
    ("mlfq", || Box::new(Mlfq)),
    ("lottery", || Box::new(Lottery)),
    ("stride", || Box::new(Stride)),
    ("cfs", || Box::new(Cfs)),
    ("lookahead", || Box::new(Lookahead)),
    ("adaptive", || Box::new(Adaptive)),
    ("momentum", || Box::new(Momentum)),
];

const TIMING_AWARE_SCHEDULERS: SchedulerTable = &[
    ("sjf", || Box::new(sjf())),
    ("srtf", || Box::new(srtf())),
    ("edf", || Box::new(edf())),
    ("llf", || Box::new(Llf)),
    ("rms", || Box::new(rms())),
    ("dms", || Box::new(dms())),
    ("ljf", || Box::new(ljf())),
    ("lrtf", || Box::new(lrtf())),
    ("hrrn", || Box::new(hrrn())),
    ("wfq", || Box::new(Wfq)),
    ("coffman", || Box::new(Coffman)),
    ("prw", || Box::new(Prw)),
];

const ADVANCED_SCHEDULERS: SchedulerTable = &[
    ("mct", || Box::new(mct())),
    ("heft", || Box::new(Heft)),
    ("benchaware", || Box::new(benchaware())),
    ("ewr", || Box::new(Ewr)),
    ("ldr", || Box::new(Ldr)),
    ("ucf", || Box::new(Ucf)),
    ("car", || Box::new(Car)),
];

/// Load-only names: `(alias, factory, note)`. Resolved after the tables, never listed.
const ALIASES: &[(&str, Make, &str)] = &[
    ("greedy", || Box::new(Random), "`greedy` is now named `random`; running random"),
    (
        "critical",
        || Box::new(Heft),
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
    if let Some(rule) = name.strip_prefix(crate::inputs::PLANNED) {
        return planned(rule, "planned:").map(|r| Box::new(planned::Planned::new(r)) as Box<dyn Scheduler>);
    }
    if let Some(rule) = name.strip_prefix(crate::inputs::REPLANNED) {
        return planned(rule, "replanned:").map(|r| Box::new(planned::Replanned::new(r)) as Box<dyn Scheduler>);
    }
    match_basic_scheduler(name)
        .or_else(|| match_priority_scheduler(name))
        .or_else(|| match_timing_aware_scheduler(name))
        .or_else(|| match_advanced_scheduler(name))
        .or_else(|| match_alias(name))
        .ok_or_else(|| format!("unknown scheduler '{name}'; valid: {}, or planned:<rule> or replanned:<rule> for any of them", names().join(", ")))
}

/// The planning rule of `<form><rule>` (`planned:` follows its plan, `planned::Planned`;
/// `replanned:` re-plans at each failure, `planned::Replanned`): a plain rule, never another form.
fn planned(rule: &str, form: &str) -> Result<Box<dyn Scheduler>, String> {
    if crate::inputs::planner_of(rule) != rule {
        return Err(format!("unknown scheduler '{form}{rule}': a day is planned with a rule, e.g. {form}srtf"));
    }
    try_from_name(rule).map_err(|e| e.replacen(&format!("'{rule}'"), &format!("'{form}{rule}'"), 1))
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
