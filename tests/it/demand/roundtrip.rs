//! A saved week against the week it came from (`export`), and a file against a facility
//! (`scenario`). Its own file beside `tests.rs`, which pins the parsing alone.
//!
//! Rewritten at rebuild slice 3. The old round trip ran fcfs only, a rule that reads no label,
//! so a label lost in the file could never show; it also wrote `priority: 0` for "none". Now:
//! a week is saved and re-run under each rule that READS a label the file carries, a file
//! declaring every field is read and written back to itself. (The step-weight and service-time
//! labels a file could not carry are gone: heft and coffman rank on the plan, which a file holds.)
//!
//! Moved from `src/protocol/roundtrip.rs` (crates phase 1, behaviour-preserving): it runs the engine
//! and the scheduler, which sit ABOVE `protocol`, so it is an integration test now.

use simlab::demand::DemandEvent;
use simlab::parameters::Parameters;
use simlab::protocol::{describe, export, from_json, parse, scenario};
use simlab::scheduler::inputs::Source;
use simlab::{engine, graph::Graph, scheduler};

/// The page's "Screens" preset: plates and rounds both vary.
fn screens(rule: &str) -> Parameters {
    Parameters {
        scheduler_type: rule.into(), total_experiments: 120, samples_min: 2, samples_max: 3, steps_min: 3, steps_max: 5,
        ..Default::default()
    }
}

/// The week written for the random layout `params` builds, as the page writes it.
fn saved(events: &[DemandEvent], params: &Parameters) -> String {
    export::to_text(&export::week(events, (&Graph::build(params), params)).expect("the week exports"))
}

fn run(params: &Parameters, events: &[DemandEvent]) -> engine::Results {
    let g = Graph::build(params);
    engine::run(&g, params, events, 42, &*scheduler::from_name(&params.scheduler_type))
}

/// Every metric and every stamp of every dot, but not `inputs`: what a generated run DREW for
/// its rule, the saved file DECLARES, so the two runs disagree on exactly that and nothing else.
fn stamps(r: &engine::Results) -> serde_json::Value {
    let mut v = serde_json::to_value(r).expect("results serialize");
    v.as_object_mut().expect("an object").remove("inputs");
    v
}

/// The whole promise of "Save as a file": read back under the rule that ranks on a label, the
/// file IS the run. fcfs reads nothing, heft and coffman read the plan; lottery, priority, edf
/// and rms each read a label the file now carries (rms on a week of recurring work only: a one-shot experiment has no
/// period, so rms has nothing to order on a week without recurring work).
#[test]
fn a_saved_week_runs_exactly_as_the_week_it_came_from_under_each_rule_that_reads_a_label() {
    let rms = Parameters { total_experiments: 0, periodic_experiments: 3, ..screens("rms") };
    for params in [screens("fcfs"), screens("lottery"), screens("priority"), screens("edf"), screens("heft"), screens("coffman"), rms] {
        let rule = params.scheduler_type.clone();
        let events = simlab::demand::generate(&params, 42);
        assert!(events.len() > 20, "{rule}: a week to compare, got {}", events.len());
        assert!(export::caveats(&events, (&Graph::build(&params), &params)).is_empty(), "{rule}: {:?}", export::caveats(&events, (&Graph::build(&params), &params)));
        let back = from_json(&saved(&events, &params), &params, 42).unwrap_or_else(|e| panic!("{rule}: a saved week loads: {e}"));
        assert_eq!(back.len(), events.len());
        let same = |b: &DemandEvent, e: &DemandEvent| {
            (b.time, b.deadline, b.priority, b.tickets, b.period) == (e.time, e.deadline, e.priority, e.tickets, e.period)
        };
        assert!(back.iter().zip(&events).all(|(b, e)| same(b, e)), "{rule}: a label changed in the file");
        let (generated, loaded) = (run(&params, &events), run(&params, &back));
        assert_eq!(stamps(&loaded), stamps(&generated), "{rule}");
        let drawn = |r: &engine::Results| r.inputs.iter().filter(|s| s.source == Source::Drawn).count();
        assert_eq!(drawn(&loaded), 0, "{rule}: a file's labels are declared, never drawn");
        assert_eq!(drawn(&generated) > 0, rule == "lottery" || rule == "priority", "{rule}: {:?}", generated.inputs);
    }
}

/// File -> events -> file is the identity for every field the format has.
#[test]
fn a_file_declaring_every_field_writes_back_to_itself() {
    let text = r#"{"experiments":[
        {"samples":2,"submit_time":0.0,"priority":0,"deadline":900.0,"tickets":3,"class":2,"task":"qc","period":120.0,"measure":[1],
         "steps":[{"kind":"liquid","samples":[0,1],"deps":[],"duration":0.0},
                  {"kind":"incubate","samples":[0],"deps":[0],"duration":30.0,"max_wait":0.0}]},
        {"samples":1,"submit_time":120.0,"task":"qc","period":120.0,"steps":[{"kind":"liquidslow","samples":[0],"deps":[],"duration":0.0}]}]}"#;
    let params = Parameters::default();
    let events = from_json(text, &params, 42).expect("valid");
    assert_eq!((events[0].priority, events[1].priority), (Some(0), None), "an explicit 0 and an absent priority stay apart");
    let again = parse(&saved(&events, &params)).expect("its own output parses");
    assert_eq!(format!("{:?}", again.experiments), format!("{:?}", parse(text).expect("valid").experiments));
}

/// A fixed workload (the default one plate, one round) has its plan drawn at arrival like any
/// other since rebuild slice 4, trash, measured plates and storage minutes included, so its
/// file has no caveat and IS the run. It used to walk the drawn path, and a DAG was drawn at
/// export to stand in for one, with a caveat saying the file was not the run on screen.
#[test]
fn a_fixed_workload_saves_without_a_caveat_and_runs_as_it_came() {
    let params = Parameters { total_experiments: 60, samples_min: 2, samples_max: 2, steps_min: 3, steps_max: 3, ..Default::default() };
    let events = simlab::demand::generate(&params, 42);
    assert!(events.iter().any(|e| e.dag.as_ref().is_some_and(|d| !d.trash.is_empty())), "nothing discarded to carry");
    assert!(export::caveats(&events, (&Graph::build(&params), &params)).is_empty(), "{:?}", export::caveats(&events, (&Graph::build(&params), &params)));
    let back = from_json(&saved(&events, &params), &params, 42).expect("a saved week loads");
    assert_eq!(stamps(&run(&params, &back)), stamps(&run(&params, &events)));
}

/// "Do not write a file that cannot load": a share of 0 tickets (or more than a file holds) is
/// refused by name at export, never written for `validate` to refuse, nor clamped.
#[test]
fn a_share_a_file_cannot_hold_is_refused_at_export_not_written() {
    let params = screens("lottery");
    let mut events = simlab::demand::generate(&params, 42);
    events[3].tickets = Some(0);
    let e = export::week(&events, (&Graph::build(&params), &params)).map(|_| ()).unwrap_err();
    assert!(e.starts_with("experiment 3: carries 0 tickets") && e.contains("ticket_min"), "{e}");
    events[3].tickets = Some(u32::MAX as usize + 1);
    assert!(export::week(&events, (&Graph::build(&params), &params)).map(|_| ()).unwrap_err().contains("more than a file holds"));
}

fn lab(text: &str) -> lab_manifest::Manifest {
    lab_manifest::parse(text).expect("a valid lab")
}

const NO_MULTI_LONG: &str = "[[bench]]\nname = \"A\"\ninstruments = [{ name = \"H\", capacity = \"single\", duration = \"short\" }, \
    { name = \"R\", capacity = \"single\", duration = \"long\" }, { name = \"L\", capacity = \"multi\", duration = \"short\" }, { name = \"B\", capacity = \"trash\" }]";

/// A step on a class the lab lacks is a message naming the file's own indices, not the
/// scheduler's panic.
#[test]
fn a_step_on_a_class_the_lab_lacks_is_refused_by_name() {
    let file = r#"{"experiments":[{"samples":1,"steps":[{"kind":"liquid","samples":[0],"deps":[]}]},
        {"samples":1,"steps":[{"kind":"liquid","samples":[0],"deps":[]},{"kind":"liquidslow","samples":[0],"deps":[0]}]}]}"#;
    let e = scenario(&mut Parameters::default(), file, Some(&lab(NO_MULTI_LONG)), 42).map(|_| ()).unwrap_err();
    assert_eq!(e, "experiment 1: step 1 needs a Multi/Long instrument, and this lab has none");
    let ok = file.replace("liquidslow", "liquid");
    let (g, events) = scenario(&mut Parameters::default(), &ok, Some(&lab(NO_MULTI_LONG)), 42).expect("held classes run");
    assert_eq!((g.nodes.len(), events.len()), (4, 2));
}

/// The random layout is checked the way `simulate` checks it.
#[test]
fn an_impossible_random_layout_is_refused_before_the_file_is_read() {
    let mut p = Parameters { ipb_num: 4, ..Default::default() };
    assert!(scenario(&mut p, "{}", None, 42).map(|_| ()).unwrap_err().contains("ipb_num = 4"));
}

#[test]
fn describe_says_what_a_file_holds() {
    let params = screens("fcfs");
    let text = saved(&simlab::demand::generate(&params, 42), &params);
    let d = describe(&scenario(&mut params.clone(), &text, None, 42).expect("valid").1);
    assert_eq!((d.experiments, d.samples), (120, (2, 3)));
    assert!(d.steps.0 >= 3 && d.last_arrival > 0.0 && d.last_arrival < 10080.0, "{d:?}");
}

/// No rule ranks on plates times rounds any more (rebuild slice 12 deleted the estimate), so a
/// week drawn for fcfs and read by a rule that lacks its label has nothing to caveat in the save:
/// the old sentence about rounds against steps claimed a mechanism that no longer exists.
#[test]
fn a_week_a_rule_lacks_a_label_for_carries_no_rounds_against_steps_caveat() {
    let params = screens("lottery");
    let events = simlab::demand::generate(&Parameters { scheduler_type: "fcfs".into(), ..params.clone() }, 42);
    assert!(events.iter().any(|e| e.tickets.is_none()), "a week with tickets missing");
    let counts = |e: &simlab::demand::DemandEvent| e.dag.as_deref().is_some_and(|d| export::processing(d).len() != e.steps);
    assert!(events.iter().any(counts), "a week whose file would count steps where it counted rounds: the old caveat's condition");
    assert!(export::caveats(&events, (&Graph::build(&params), &params)).is_empty());
}

/// A generated week saved on a declared lab is written in the lab's own times: exact where a
/// class's instruments share a constant time (no caveat, the file runs as the week ran), and an
/// average with a caveat where two readers differ or one draws its time from a distribution.
#[test]
fn a_lab_week_is_written_in_the_labs_own_times() {
    let readers = |slow: &str| lab(&format!("[[bench]]\nname = \"A\"\ninstruments = [{{ name = \"H\", capacity = \"single\", duration = \"short\", processing_time = 2 }}, \
        {{ name = \"R1\", capacity = \"single\", duration = \"long\", processing_time = 6 }}, {{ name = \"R2\", capacity = \"single\", duration = \"long\", processing_time = {slow} }}, {{ name = \"B\", capacity = \"trash\" }}]"));
    for (slow, caveats) in [("6", 0), ("20", 1), (r#"{ distribution = "uniform", min = 4.0, max = 8.0 }"#, 1)] {
        let mut p = Parameters { class_mix: [1.0, 0.0, 0.0], ..screens("fcfs") };
        let (g, events) = simlab::labweek::scenario(&readers(slow), &mut p, 3).expect("a walkable lab");
        assert_eq!(export::caveats(&events, (&g, &p)).len(), caveats, "readers at 6 and {slow}");
        let text = export::to_text(&export::week(&events, (&g, &p)).expect("the week exports"));
        let back = from_json(&text, &p, 42).expect("a saved week loads");
        assert_eq!(stamps(&engine::run(&g, &p, &back, 42, &*scheduler::from_name("fcfs"))) == stamps(&engine::run(&g, &p, &events, 42, &*scheduler::from_name("fcfs"))), caveats == 0);
    }
}

/// A generated week saved on a lab that states types says the file names none (#60): the types
/// are drawn when the week runs, after the file is written.
#[test]
fn a_typed_lab_week_says_its_file_names_no_type() {
    let typed = |t: &str| lab(&format!("[[bench]]\nname = \"A\"\ninstruments = [{{ name = \"H\", capacity = \"single\", duration = \"short\", processing_time = 2 }}, \
        {{ name = \"R\", {t} capacity = \"single\", duration = \"long\", processing_time = 6 }}, {{ name = \"B\", capacity = \"trash\" }}]"));
    for (t, caveats) in [("", 0), ("type = \"Reader\",", 1)] {
        let mut p = Parameters { class_mix: [1.0, 0.0, 0.0], ..screens("fcfs") };
        let (g, events) = simlab::labweek::scenario(&typed(t), &mut p, 3).expect("a walkable lab");
        assert_eq!(export::caveats(&events, (&g, &p)).len(), caveats, "type {t:?}");
    }
}

fn load_ok(text: &str) -> Vec<DemandEvent> {
    from_json(text, &Parameters::default(), 42).expect("valid submission")
}

/// Every label reaches the event, and a declared `measure` is what the walk measures: those
/// plates and no others, with no draw (absent, the walk still draws a subset).
#[test]
fn declared_labels_reach_the_event_and_measure_decides_the_measured_plates() {
    let text = r#"{"experiments":[{"samples":3,"priority":0,"tickets":7,"class":1,"task":"qc","period":30.0,"measure":[2],
        "steps":[{"kind":"liquid","samples":[0,1,2],"deps":[],"max_wait":4.0}]}]}"#;
    let e = &load_ok(text)[0];
    assert_eq!((e.priority, e.tickets, e.class, e.task.as_deref(), e.period), (Some(0), Some(7), Some(1), Some("qc"), Some(30.0)));
    let dag = e.dag.as_ref().unwrap();
    assert_eq!((dag.measure.clone(), dag.steps[1].max_wait), (Some(vec![2]), Some(4.0)));
    let p = Parameters { fail_rate: 0.0, ..Parameters::default() };
    let g = simlab::graph::Graph::build(&p);
    let r = simlab::engine::run(&g, &p, &load_ok(text), 42, &*simlab::scheduler::from_name("fcfs"));
    let measured: Vec<bool> = r.experiments[0].path.dots.iter().map(|d| d.measured).collect();
    assert_eq!(measured, [false, false, true]);
}

/// A file's instrument types are written back, so a saved week asks for the same instruments.
#[test]
fn instrument_types_round_trip() {
    let text = r#"{"experiments":[{"samples":1,"measure_type":"Reader","steps":[{"kind":"incubate","type":"Incubator","samples":[0],"deps":[],"duration":5.0}]}]}"#;
    let params = Parameters::default();
    let events = from_json(text, &params, 1).unwrap();
    let back = export::week(&events, (&Graph::build(&params), &params)).unwrap();
    let e = &back.experiments[0];
    assert_eq!((e.steps[0].instrument_type.as_deref(), e.measure_type.as_deref()), (Some("Incubator"), Some("Reader")));
}
