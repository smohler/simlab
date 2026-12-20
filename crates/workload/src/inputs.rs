// Moved from `sim/scheduler/inputs.rs` (crates phase 1, behaviour-preserving): it reads only
// `demand` and `parameters`, so it belongs with the workload, below the scheduler. `scheduler::inputs`
// still resolves through `pub use crate::inputs;`.
//! What a rule reads from each experiment, and where every value came from (rebuild slice 3).
//! Replaces `provenance.rs`, whose answer was a stderr NOTE alone.
//!
//! Two front doors, two answers, as the user decided:
//!
//! - **An experiment file** declares its labels. A file that lacks an input a rule ranks on is
//!   REFUSED by name ([`check`]), never run on a stand-in: `edf needs a deadline on every
//!   experiment; 3 of 40 have none (ids 4, 17, 23); declare "deadline" in the file`.
//! - **A generated run** has the stream switched on for the rule that ranks on it ([`supply`],
//!   S-151's auto-enable), and says so: [`report`] fills `Results.inputs`, which the CLI summary
//!   prints and the page shows beside the week.
//!
//! What is still a stand-in is reported the same way, never silent. No random label remains: the
//! `service_time` label is gone (slice 7b: sjf, ljf, srtf, lrtf and hrrn rank on the plan's own
//! work) and so is `step_weight` (slice 10: heft ranks on the plan's minutes and coffman on its
//! DAG), and those rules read no label. mlfq on a file without priorities enters every job at the top level (the textbook rule), and
//! the report counts each one; multilevel on a file with no class bands the priority, and the
//! report counts each one. edf, dms, rms and llf (slice 7a) read real labels only: the
//! experiments they lack one for are reported as the rule's own definition (infinite laxity,
//! background work), not as a stand-in.
//!
//! A GENERATED run of rms with no recurring experiment has nothing to order, and a front end
//! with an error channel refuses it by name ([`check_week`]).

use crate::demand::DemandEvent;
use crate::parameters::Parameters;

/// A label a rule ranks on. Only the fields a rank is a FUNCTION of.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Input {
    Deadline,
    Priority,
    Tickets,
    Period,
    /// multilevel's class. A declared `class`, or failing that the band of the `priority`.
    Class,
}

/// How much of a run must carry the input before a FILE may run under the rule.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Need {
    /// Every experiment: one without it is a refusal.
    Every,
    /// At least one: rms needs a recurring task to order, and llf a deadline (a job without
    /// one has infinite laxity in the textbook rule). Experiments without it are reported.
    Any,
    /// Read when present; a missing one is a reported stand-in, not a refusal.
    Optional,
}

impl Input {
    /// The `DemandEvent` (and experiment-file) field.
    pub fn field(self) -> &'static str {
        match self {
            Input::Deadline => "deadline",
            Input::Priority => "priority",
            Input::Tickets => "tickets",
            Input::Period => "period",
            Input::Class => "class",
        }
    }

    fn has(self, e: &DemandEvent) -> bool {
        match self {
            Input::Deadline => e.deadline.is_some() || own_due(e),
            Input::Priority => e.priority.is_some(),
            Input::Tickets => e.tickets.is_some(),
            Input::Period => e.period.is_some(),
            Input::Class => e.class.is_some() || e.priority.is_some(),
        }
    }

    /// The label with its article, for a sentence: "a deadline", "tickets".
    fn noun(self) -> &'static str {
        match self {
            Input::Deadline => "a deadline",
            Input::Priority => "a priority",
            Input::Tickets => "tickets",
            Input::Period => "a period",
            Input::Class => "a class (or a priority)",
        }
    }
}

/// Some step of `e` states its own due time (`due` or `expires`, issue #40): the deadline rules
/// rank it on that, so it carries a deadline as far as they are concerned.
fn own_due(e: &DemandEvent) -> bool {
    e.dag.as_ref().is_some_and(|d| d.steps.iter().any(|s| s.window.due.is_some() || s.window.expires.is_some()))
}

/// The prefix of a rule that follows the timetable another rule plans for the day
/// (`planned:srtf`, `scheduler::planned`).
pub const PLANNED: &str = "planned:";
/// The same, and at each failure the rest of the day planned again with its rule (`replanned:srtf`).
pub const REPLANNED: &str = "replanned:";
/// The same, and at each failure only the failed instrument's work moved, each entry to where
/// inserting it costs least (`reinserted:srtf`, insertion repair, `scheduler::planned::replan`).
pub const REINSERTED: &str = "reinserted:";
/// `planned:` and `reinserted:` followed NON-DELAY: no instrument idles while a plate waits in
/// its queue, even when the entry its plan serves next is not there (`planned-nd:srtf`).
pub const PLANNED_ND: &str = "planned-nd:";
pub const REINSERTED_ND: &str = "reinserted-nd:";

/// The rule that decides for `rule`: the planning rule of `planned:<rule>` or another of the
/// forms above, else `rule` itself. Such a rule reads what its planner reads, since the planner
/// ranks on it.
pub fn planner_of(rule: &str) -> &str {
    [PLANNED, REPLANNED, REINSERTED, PLANNED_ND, REINSERTED_ND].iter().find_map(|f| rule.strip_prefix(f)).unwrap_or(rule)
}

/// What `rule` reads, by the name `scheduler::from_name` takes. Empty for the rules that rank
/// on the graph and the calendar alone, and for heft and coffman, which read the experiment's own
/// plan (its minutes and its DAG). multilevel reads the `class` a file declares, or failing that the
/// band of its `priority` (slice 9; the run reports each experiment it banded). llf needs only SOME deadline: a job without one
/// has infinite laxity (`tests/it/textbook/length/llf.rs`), which is the rule's definition, not
/// a stand-in, and is reported as such. rms needs at least one periodic task: aperiodic work is
/// background, which is its definition too.
pub fn reads(rule: &str) -> &'static [(Input, Need)] {
    use Input::*;
    use Need::*;
    match planner_of(rule) {
        "edf" | "dms" => &[(Deadline, Every)],
        "llf" => &[(Deadline, Any)],
        "priority" => &[(Priority, Every)],
        "multilevel" => &[(Class, Every)],
        "mlfq" => &[(Priority, Optional)],
        "lottery" | "stride" | "cfs" | "wfq" => &[(Tickets, Every)],
        "rms" => &[(Period, Any)],
        _ => &[],
    }
}

/// Refuse a GENERATED week no rule can run on: rms ranks tasks by period, and a week with no
/// recurring stream (`periodic_experiments`, `periodic_period`) has none. The streams cannot be
/// switched on for it, because recurring work ADDS arrivals and would change N. `Err` is the
/// message, fit to print; every other rule is accepted.
pub fn check_week(rule: &str, params: &Parameters) -> Result<(), String> {
    if planner_of(rule) != "rms" || (params.periodic_experiments > 0 && params.periodic_period > 0.0) {
        return Ok(());
    }
    Err("no periodic tasks: rms has nothing to order; it ranks recurring tasks by period, so set \
         periodic_experiments above 0 (and periodic_period), or choose another rule"
        .to_string())
}

/// How many of `events` lack `input`.
pub fn missing(input: Input, events: &[DemandEvent]) -> usize {
    events.iter().filter(|e| !input.has(e)).count()
}

/// Refuse `events` (a file's, in FILE order, so the ids are its own indices) when they lack an
/// input `rule` needs. `Err` is the message, fit to print.
pub fn check(rule: &str, events: &[DemandEvent]) -> Result<(), String> {
    for &(input, need) in reads(rule) {
        let missing: Vec<usize> = events.iter().filter(|e| !input.has(e)).map(|e| e.experiment_id).collect();
        match need {
            Need::Every if !missing.is_empty() => return Err(lacking(rule, input, &missing, events.len())),
            Need::Any if missing.len() == events.len() => return Err(nothing_to_order(rule, input)),
            _ => {}
        }
    }
    Ok(())
}

fn lacking(rule: &str, input: Input, missing: &[usize], of: usize) -> String {
    let shown: Vec<String> = missing.iter().take(8).map(usize::to_string).collect();
    let more = if missing.len() > shown.len() { ", ..." } else { "" };
    format!(
        "{rule} needs {} on every experiment; {} of {of} have none (ids {}{more}); declare \"{}\" in the file",
        input.noun(), missing.len(), shown.join(", "), input.field()
    )
}

fn nothing_to_order(rule: &str, input: Input) -> String {
    let which = if input == Input::Period { "the recurring experiments" } else { "the experiments that have one" };
    format!(
        "{rule} needs {}: no experiment in the file declares one, so {rule} has nothing to order; \
         declare \"{}\" on {which}",
        input.noun(), input.field()
    )
}

/// One stream [`supply`] switched on: the input and the range it now draws from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Switched {
    pub input: Input,
    pub lo: f64,
    pub hi: f64,
}

/// The range each stream is switched on with, from the sweep in S-151 that measured the
/// discrimination. Wide enough to order 900 experiments and complexity-independent.
const ON: (usize, u8) = (100, 10);

/// An enabled priority stream starts at ONE: the range S-151 measured, kept so no generated
/// run moves (a drawn 0 is a real priority since `priority` became an `Option`).
const PRIORITY_FLOOR: u8 = 1;

/// Selecting a rule switches on the stream it ranks on when that stream is OFF (`*_max` at or
/// below its floor), and says which. A range already set is never touched, so an explicit
/// config still rules. Deadlines are always drawn (`streams::assign_deadlines`), so they never
/// need switching; a period cannot be, because recurring work MANUFACTURES arrivals and would
/// change N (rms then treats every experiment as background work, which [`report`] counts).
pub fn supply(rule: &str, params: &Parameters) -> (Parameters, Vec<Switched>) {
    supply_for(reads(rule), params)
}

/// [`supply`] for a rule's own `needs` (`Scheduler::needs`), the list the engine reports from.
pub fn supply_for(needs: &[(Input, Need)], params: &Parameters) -> (Parameters, Vec<Switched>) {
    let mut out = params.clone();
    let mut switched = Vec::new();
    for &(input, _) in needs {
        // A class has no stream of its own: the run draws priorities, which multilevel bands.
        let input = if input == Input::Class { Input::Priority } else { input };
        if let Some((lo, hi)) = switch_on(&mut out, input) {
            switched.push(Switched { input, lo, hi });
        }
    }
    (out, switched)
}

/// Turn one stream on if it is off; the range it now draws from, or `None` if left alone.
fn switch_on(p: &mut Parameters, input: Input) -> Option<(f64, f64)> {
    match input {
        Input::Tickets if p.ticket_max <= p.ticket_min => p.ticket_max = ON.0,
        Input::Priority | Input::Class if p.priority_max <= p.priority_min => (p.priority_min, p.priority_max) = (PRIORITY_FLOOR, ON.1),
        _ => return None,
    }
    Some(range(p, input))
}

fn range(p: &Parameters, input: Input) -> (f64, f64) {
    match input {
        Input::Tickets => (p.ticket_min as f64, p.ticket_max as f64),
        Input::Priority | Input::Class => (p.priority_min as f64, p.priority_max as f64),
        Input::Deadline => (p.deadline_slack_min, p.deadline_slack_max),
        Input::Period => (p.periodic_period, p.periodic_period),
    }
}

// Moved beside `inputs` from `sim/scheduler/inputsreport.rs` at crates 4 (behaviour-preserving):
// it was a `#[path]` child while `src/` was at its file limit.
mod report;
pub use report::{Source, Supplied, announce, report_for};
