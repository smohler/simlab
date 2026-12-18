//! `Results.inputs`: what the run supplied, and what it stood in for, one sentence each.
//! Split from `inputs.rs` (the refusal and the switch) so each file holds one question.
//!
//! Only what the PERSON did not provide is listed. A range they set, or a label their file
//! declared, is their own input and needs no disclosure; an empty list means every input the
//! rule ranks on came from them.

use super::{Input, Need, Switched, supply_for};
use crate::demand::DemandEvent;
use crate::parameters::Parameters;

/// Where a value the person did not provide came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Drawn by a stream the run switched on because the rule ranks on it.
    Drawn,
    /// Missing, so the rule treated it as the rule itself defines (`stand_in_for`): one ticket,
    /// no deadline, background work, the lowest priority. Counted, never silent.
    StandIn,
}

/// One input the run supplied or stood in for.
#[derive(Clone, PartialEq, Debug, serde::Serialize)]
pub struct Supplied {
    pub input: Input,
    pub source: Source,
    /// How many experiments carry the supplied value (or the stand-in).
    pub experiments: usize,
    pub of: usize,
    /// The sentence the CLI summary prints and the page shows.
    pub note: String,
}

/// What `rule` (the registry name of the rule that RAN, `Scheduler::name`) read that the person
/// did not provide, given its `Scheduler::needs`, for `events` generated under `params` (or
/// loaded from a file, whose labels are declared and never drawn). Since rebuild slice 5b the
/// engine names the rule it ran, so a comparison that runs one week under several rules reports
/// each rule's own inputs. A stream is reported as drawn only when the week carries it
/// (`demand::generate` switched it on for `params.scheduler_type`); a rule run on a week drawn
/// for another rule is told what it lacks as a stand-in instead.
pub fn report_for(rule: &str, needs: &[(Input, Need)], params: &Parameters, events: &[DemandEvent]) -> Vec<Supplied> {
    let generated = events.iter().any(|e| !e.from_file);
    let mut out: Vec<Supplied> = Vec::new();
    if generated {
        out.extend(supply_for(needs, params).1.into_iter().map(|s| drawn(rule, s, events)).filter(|s| s.experiments > 0));
    }
    for &(input, _) in needs {
        let missing = super::missing(input, events);
        if missing > 0 {
            out.push(stand_in(rule, input, missing, events.len()));
        }
    }
    out.extend(banded(rule, needs, events));
    out
}

/// multilevel on experiments that declare a priority but no class: the class is its band.
fn banded(rule: &str, needs: &[(Input, Need)], events: &[DemandEvent]) -> Option<Supplied> {
    let n = events.iter().filter(|e| e.class.is_none() && e.priority.is_some()).count();
    if n == 0 || !needs.iter().any(|&(i, _)| i == Input::Class) {
        return None;
    }
    let note = format!(
        "class: {n} of {} experiments declare none, so {rule} used the band of their priority (8-10 is class 0, the top queue; 4-7 class 1; 0-3 class 2)",
        events.len()
    );
    Some(Supplied { input: Input::Class, source: Source::StandIn, experiments: n, of: events.len(), note })
}

fn drawn(rule: &str, s: Switched, events: &[DemandEvent]) -> Supplied {
    let n = events.iter().filter(|e| s.input.has(e)).count();
    let note = format!(
        "{}: drawn {} for {n} of {} experiments, because {rule} ranks on {} and the run set none",
        s.input.field(), span(s), events.len(), s.input.field()
    );
    Supplied { input: s.input, source: Source::Drawn, experiments: n, of: events.len(), note }
}

/// `[lo, hi)`, as the streams draw it (`gen_range(lo..hi)`); priority's range is inclusive.
fn span(s: Switched) -> String {
    match s.input {
        Input::Priority => format!("from {} to {}", s.lo, s.hi),
        _ => format!("from [{}, {})", s.lo, s.hi),
    }
}

fn stand_in(rule: &str, input: Input, missing: usize, of: usize) -> Supplied {
    let note = format!(
        "{}: {missing} of {of} experiments had none, so {rule} ranked them on {}",
        input.field(), stand_in_for(rule, input)
    );
    Supplied { input, source: Source::StandIn, experiments: missing, of, note }
}

/// What the rule does with an experiment that lacks `input`, as each rule's code does it:
/// edf and dms rank a missing deadline at infinity, so it is served after every experiment that
/// has one; llf's is infinite laxity; the four share rules (lottery, stride, cfs, wfq) give it one
/// ticket (`shares::tickets`); rms's missing period is background work; priority reads none as 0;
/// mlfq enters it at the top level; multilevel puts a missing class in the bottom one. Each
/// sentence is pinned to the behaviour by `tests/it/cli/inputs.rs`.
fn stand_in_for(rule: &str, input: Input) -> &'static str {
    let rule = super::planner_of(rule);
    match input {
        Input::Deadline if rule == "llf" => "infinite laxity (a job with no deadline yields to every job that has one)",
        Input::Deadline => "an infinite deadline (served after every experiment that has one)",
        Input::Tickets => "one ticket each (an equal share)",
        Input::Period => "background work (served only when no recurring job waits at that instrument)",
        Input::Priority if rule == "mlfq" => "the top level, where the textbook has every new job enter",
        Input::Priority => "priority 0, the lowest (after every higher priority; it ties FIFO with a declared 0)",
        Input::Class => "the bottom class",
    }
}

/// Each line on stderr and in the journal (S-171), for a front end that has no summary of its
/// own to print them in (the HTTP route); the run proceeds either way.
pub fn announce(inputs: &[Supplied]) {
    for s in inputs {
        crate::journal::say(format!("NOTE: {}", s.note));
    }
}
