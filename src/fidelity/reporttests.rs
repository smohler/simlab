//! The two derived facts in `report.rs`: what share of a run a device did, and what a run
//! says when no device answered (S-146). Plus [`Run::notes`], which both front ends print.
//!
//! `note()` returns its sentence rather than printing it because a silent fleet exits 0
//! either way — the exit status is the defect, so the LINE is what these assert on.

use super::{Clamp, Floor, Performed, Ranked, Run, Silence};
use crate::fidelity::Fidelity;
use crate::parameters::Parameters;

/// The clamp is a difference, not a threshold: one experiment short is still short, a run
/// caught before anything was admitted SAYS zero, and a complete run says nothing.
#[test]
fn the_clamp_is_the_gap_between_what_was_asked_for_and_what_got_in() {
    assert_eq!(Clamp::of(40, 23), Some(Clamp { requested: 40, run: 23 }));
    assert_eq!(Clamp::of(40, 39).map(|c| c.run), Some(39));
    assert_eq!(Clamp::of(40, 0), Some(Clamp { requested: 40, run: 0 }));
    assert_eq!(Clamp::of(40, 40), None, "a complete run has nothing to caveat");
}

fn silence(timed_out: usize, submitted: usize) -> Silence {
    Silence { timed_out, submitted }
}

/// Half is not a majority — the boundary is where the voice changes, so both sides are
/// pinned — and a fleet that answered everything gets no line at all.
#[test]
fn exactly_half_timing_out_is_not_yet_a_majority_and_none_says_nothing() {
    assert!(!silence(2, 4).majority(), "2 of 4");
    assert!(silence(3, 4).majority(), "3 of 4");
    assert_eq!(silence(0, 47).note(), None);
    assert_eq!(silence(0, 0).note(), None, "and neither does a run that submitted nothing");
}

/// A minority is a caveat naming the metric it contaminates; a majority (S-146's clause)
/// is not a caveated measurement of a fleet and must not be readable as one.
#[test]
fn a_minority_is_a_note_and_a_majority_is_not_a_fleet_measurement() {
    let note = silence(3, 47).note().expect("3 timeouts is something to say");
    assert!(note.starts_with("NOTE: 3 of 47 operations timed out;") && note.contains("reroutes"), "{note}");
    let loud = silence(12, 12).note().expect("a wholly silent fleet says so");
    assert!(loud.starts_with("NOT A FLEET MEASUREMENT: 12 of 12 operations timed out;"), "{loud}");
    assert!(!loud.contains("NOTE"), "a majority must not read as a caveat: {loud}");
}

/// A share is over RECORDED visits, and a run with none divides by zero: 0%, not NaN.
#[test]
fn the_device_share_of_a_run_with_no_visits_is_zero_not_a_nan() {
    assert_eq!(Performed { by_devices: 0, visits: 0 }.share(), 0.0);
    assert!((Performed { by_devices: 3, visits: 4 }.share() - 75.0).abs() < 1e-9);
}

/// A run with nothing to caveat, around the cheapest REAL `Results` there is: that type has
/// no `Default`, and a hand-built stand-in here would be a second definition of it.
fn quiet() -> Run {
    let params = Parameters { total_experiments: 1, ..Default::default() };
    let events = crate::demand::generate(&params, 42);
    let spec = crate::fidelity::spec(&params, 42, 1.0, 600).unwrap();
    crate::fidelity::run(&params, &events, Fidelity::Local, &spec).expect("local never fails")
}

/// A local run is metrics and no commentary, and a caveat that does not apply is absent,
/// not blank: one fact, one line.
#[test]
fn a_run_says_only_the_facts_that_apply() {
    assert!(quiet().notes(600).is_empty(), "a local run has no clamp, no floor and no fleet");
    let said = Run { fleet: Some(super::Record::default()), ..quiet() }.notes(600);
    assert_eq!(said.len(), 1, "one fact, one line: {said:?}");
    assert!(said[0].starts_with("Fleet: 0 devices up"), "{said:?}");
}

/// Every line, in the order a reader scans them. Each string is what `dispatch.rs` printed
/// before S-171 moved the formatting here, so this is what pins the CLI's output unchanged.
#[test]
fn every_note_is_the_line_the_cli_printed_and_the_order_is_the_one_it_printed_it_in() {
    let full = Run {
        clamp: Some(Clamp { requested: 900, run: 240 }),
        floor: Some(Floor { minutes: 6.0, shortest: 2.5 }),
        discovery: Some(1.25),
        fleet: Some(super::Record { containers_up: 8, startup_secs: 198.3, report: String::new() }),
        performed: Some(Performed { by_devices: 42, visits: 49 }),
        silence: Some(Silence { timed_out: 3, submitted: 47 }),
        ..quiet()
    };
    assert_eq!(full.notes(600), vec![
        "NOTE: 3 of 47 operations timed out; the host stopped waiting and treated each as a \
         refusal, so the reroutes below include devices that were only silent",
        "NOTE: the 600s time budget clamped this run to 240 of 900 experiments",
        "NOTE: the fleet polls every 6.0 simulated minutes, longer than its quickest \
         2.5-minute operation; idle and cycle time below are mostly transport (raise --time-factor)",
        "Discovery cost:  +1.2 min per reroute (cloud minus the same run in-process)",
        "Fleet: 8 devices up in 198.3s of REAL time",
        "Devices performed: 42 of 49 visits (85.7%); the rest is the host's own calendar",
    ]);
}

/// S-157: a run that spent part of its span under another policy names every policy and
/// where each switch fell, and the line travels with the metrics.
#[test]
fn a_switched_run_names_every_policy_and_the_offset_of_each_switch() {
    let ranked = Ranked { policies: vec!["random".into(), "edf".into()], switched_after: vec![12.34] };
    assert_eq!(
        ranked.line(),
        "Policies: random then edf — switched at 12.3s into the run, each with nothing in flight"
    );
    let three = Ranked { policies: vec!["random".into(), "edf".into(), "sjf".into()], switched_after: vec![4.0, 9.5] };
    let said = Run { ranked: Some(three), ..quiet() }.notes(600);
    assert!(said.len() == 1 && said[0].contains("random then edf then sjf") && said[0].contains("4.0s, 9.5s"), "{said:?}");
}

/// The wrapper's own record builds the line: none for a run nobody switched (`workflow_id`
/// already names its one policy), one for a committed switch.
#[test]
fn only_a_committed_switch_puts_the_policy_line_there() {
    let still = crate::scheduler::Switching::new(crate::scheduler::from_name("edf"), "edf");
    assert_eq!(Ranked::of(&still), None);
    let policy = crate::scheduler::Switching::new(crate::scheduler::from_name("random"), "random");
    policy.request("edf").expect("edf is in the registry");
    let params = crate::parameters::Parameters { total_experiments: 3, ..Default::default() };
    let r = crate::engine::run(&crate::graph::Graph::build(&params), &params, &crate::demand::generate(&params, 1), 1, &policy);
    assert_eq!(r.completed, 3, "the first admission commits the swap and the run finishes");
    let ranked = Ranked::of(&policy).expect("a switched run has a policy line");
    assert_eq!((ranked.policies, ranked.switched_after.len()), (vec!["random".to_string(), "edf".to_string()], 1));
}
