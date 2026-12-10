//! `scheduler::inputs`: a file lacking an input its rule ranks on is refused by name, and a
//! generated run reports what it supplied or stood in for. These pin the disclosure and the
//! refusal, not any rule's behaviour. Replaces `notes.rs`, which pinned the stderr NOTE.

use crate::demand::DemandEvent;
use crate::parameters::Parameters;
use crate::scheduler::inputs::{Input, Source, check, check_week, report_for, supply};

/// What the engine reports for `rule`, by the rule's registry needs.
fn report(rule: &str, params: &Parameters, events: &[DemandEvent]) -> Vec<crate::scheduler::inputs::Supplied> {
    report_for(rule, crate::scheduler::inputs::reads(rule), params, events)
}

/// A file's experiment with no label declared.
fn bare(id: usize) -> DemandEvent {
    DemandEvent { time: id as f64, experiment_id: id, samples: 1, steps: 1, from_file: true, ..DemandEvent::default() }
}

fn with(id: usize, f: impl Fn(&mut DemandEvent)) -> DemandEvent {
    let mut e = bare(id);
    f(&mut e);
    e
}

#[test]
fn a_rule_that_needs_a_label_on_every_experiment_names_the_ones_without() {
    let events = [with(0, |e| e.deadline = Some(9.0)), bare(1), with(2, |e| e.deadline = Some(9.0)), bare(3)];
    let e = check("edf", &events).unwrap_err();
    assert_eq!(e, "edf needs a deadline on every experiment; 2 of 4 have none (ids 1, 3); declare \"deadline\" in the file");
    let cases = [("priority", "a priority", "priority"), ("multilevel", "a class (or a priority)", "class"), ("lottery", "tickets", "tickets"), ("dms", "a deadline", "deadline")];
    for (rule, noun, field) in cases {
        let e = check(rule, &[bare(0)]).unwrap_err();
        assert!(e.starts_with(&format!("{rule} needs {noun} on every experiment; 1 of 1")) && e.contains(&format!("\"{field}\"")), "{e}");
    }
}

#[test]
fn rms_and_llf_are_refused_only_when_no_experiment_carries_the_label() {
    let e = check("rms", &[bare(0), bare(1)]).unwrap_err();
    assert!(e.contains("rms needs a period: no experiment in the file declares one, so rms has nothing to order"), "{e}");
    assert!(check("rms", &[bare(0), with(1, |e| e.period = Some(60.0))]).is_ok());
    assert!(check("llf", &[bare(0)]).unwrap_err().starts_with("llf needs a deadline: no experiment"));
    assert!(check("llf", &[bare(0), with(1, |e| e.deadline = Some(60.0))]).is_ok());
}

/// A rule that ranks on nothing, or only on a label a file cannot carry, runs any file.
#[test]
fn rules_without_a_declarable_need_run_any_file() {
    for rule in ["fcfs", "random", "sjf", "ljf", "heft", "mlfq", "coffman", "balanced"] {
        assert!(check(rule, &[bare(0)]).is_ok(), "{rule}");
    }
}

#[test]
fn an_explicit_zero_priority_is_a_priority() {
    assert!(check("priority", &[with(0, |e| e.priority = Some(0))]).is_ok());
}

/// Generated work: the stream switched on for the rule is reported with its range and count.
#[test]
fn a_generated_run_reports_the_stream_it_switched_on() {
    let params = Parameters { scheduler_type: "lottery".into(), total_experiments: 50, ..Default::default() };
    let events = crate::demand::generate(&params, 42);
    let r = report(&params.scheduler_type, &params, &events);
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!((r[0].input, r[0].source, r[0].experiments, r[0].of), (Input::Tickets, Source::Drawn, 50, 50));
    assert!(r[0].note.starts_with("tickets: drawn from [1, 100) for 50 of 50 experiments, because lottery ranks on tickets"), "{}", r[0].note);
}

/// A range the person set is theirs: nothing is reported, and `supply` leaves it alone.
#[test]
fn a_range_the_person_set_is_not_reported() {
    let params = Parameters { scheduler_type: "lottery".into(), total_experiments: 20, ticket_min: 5, ticket_max: 9, ..Default::default() };
    assert_eq!(supply("lottery", &params).0.ticket_max, 9);
    assert!(report(&params.scheduler_type, &params, &crate::demand::generate(&params, 42)).is_empty());
}

/// An optional label a file leaves out is a stand-in, counted, and the note names it (mlfq: the
/// top level, where the textbook enters every new job).
#[test]
fn a_missing_label_is_reported_as_the_stand_in_it_became() {
    let params = Parameters { scheduler_type: "mlfq".into(), ..Default::default() };
    let r = report(&params.scheduler_type, &params, &[bare(0), bare(1)]);
    assert_eq!((r.len(), r[0].source, r[0].experiments), (1, Source::StandIn, 2));
    assert!(r[0].note.contains("priority: 2 of 2 experiments had none, so mlfq ranked them on the top level"), "{}", r[0].note);
}

/// The length and DAG rules read the plan itself (slices 7b and 10): no label, so nothing is
/// drawn, nothing is a stand-in, and the report is empty for a generated week and a file alike.
#[test]
fn the_length_and_dag_rules_read_no_label() {
    for rule in ["sjf", "ljf", "srtf", "lrtf", "hrrn", "heft", "coffman"] {
        let params = Parameters { scheduler_type: rule.into(), total_experiments: 20, ..Default::default() };
        assert!(report(rule, &params, &crate::demand::generate(&params, 42)).is_empty(), "{rule}");
        assert!(report(rule, &params, &[bare(0), bare(1)]).is_empty(), "{rule}");
    }
}

/// rms on generated work with no recurring experiments: nothing could be switched on, and the
/// stand-in is counted rather than hidden.
#[test]
fn rms_without_recurring_work_reports_its_stand_in() {
    let params = Parameters { scheduler_type: "rms".into(), total_experiments: 30, ..Default::default() };
    let r = report(&params.scheduler_type, &params, &crate::demand::generate(&params, 42));
    assert_eq!((r.len(), r[0].input, r[0].source, r[0].experiments), (1, Input::Period, Source::StandIn, 30));
    assert!(r[0].note.ends_with("so rms ranked them on background work (served only when no recurring job waits at that instrument)"), "{}", r[0].note);
}

/// A week with no recurring stream gives rms nothing to order, and the front ends that can
/// refuse do (`check_week`); every other rule, and rms with a stream, is accepted.
#[test]
fn rms_is_refused_a_week_with_no_recurring_task() {
    let none = Parameters::default();
    let err = check_week("rms", &none).unwrap_err();
    assert!(err.starts_with("no periodic tasks: rms has nothing to order"), "{err}");
    assert_eq!(check_week("edf", &none), Ok(()));
    assert_eq!(check_week("rms", &Parameters { periodic_experiments: 3, ..none.clone() }), Ok(()));
    assert!(check_week("rms", &Parameters { periodic_experiments: 3, periodic_period: 0.0, ..none }).is_err(), "a stream with no period is no task");
}

#[test]
fn a_rule_that_reads_nothing_reports_nothing() {
    let params = Parameters { total_experiments: 10, ..Default::default() };
    assert!(report(&params.scheduler_type, &params, &crate::demand::generate(&params, 42)).is_empty());
}
