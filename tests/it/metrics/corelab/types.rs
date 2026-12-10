//! Instrument types within a class: a step that names one is served only by an instrument of it
//! (or by one the lab gives no type), and one that names none by any of its class. One bench, zero
//! transit; a retrieval is 3 min, a return 1.

use super::fleet::Failing;
use super::lab::{assert_sane, run_local, run_on, scenario, Ran, LIQUID, STORE};
use simlab::parameters::Parameters;
use simlab::protocol;
use simlab::paths::Busy;
use simlab::scheduler::{from_name, names, Fcfs};

/// `(name, class duration, own time, type)` Single/Long instruments beside one Store and one Liquid.
fn lab(long: &[(&str, f64, Option<&str>)]) -> String {
    let typed = |t: &Option<&str>| t.map_or(String::new(), |t| format!("type = \"{t}\", "));
    let row = |(n, t, ty): &(&str, f64, Option<&str>)| format!("  {{ name = \"{n}\", capacity = \"single\", duration = \"long\", {}processing_time = {t:?} }},\n", typed(ty));
    let rows: String = long.iter().map(row).collect();
    super::lab::lab(&[STORE, LIQUID]).replace("  { name = \"Bin\"", &format!("{rows}  {{ name = \"Bin\""))
}

/// `n` one-plate experiments at 0, each incubating `minutes` on `needs`, then read on `reads`.
fn week(n: usize, minutes: f64, needs: Option<&str>, reads: Option<&str>) -> Vec<serde_json::Value> {
    let mut step = serde_json::json!({ "kind": "incubate", "samples": [0], "deps": [], "duration": minutes });
    if let Some(t) = needs {
        step["type"] = t.into();
    }
    let mut e = serde_json::json!({ "samples": 1, "submit_time": 0.0, "steps": [step], "measure_min": 10.0 });
    if let Some(t) = reads {
        e["measure_type"] = t.into();
    }
    vec![e; n]
}

/// How long each visit to `name` took, sorted and once each.
fn minutes_at(r: &Ran, name: &str) -> Vec<f64> {
    let mut m: Vec<f64> = r.at(name).iter().map(|v| v.end - v.start).collect();
    m.sort_by(f64::total_cmp);
    m.dedup();
    m
}

const PAIR: [(&str, f64, Option<&str>); 2] = [("Cytomat", 60.0, Some("Incubator")), ("Spark", 10.0, Some("Reader"))];

/// Eight plates at once, one incubator and one reader: under EVERY rule the incubator only
/// incubates and the reader only reads, so the last incubation starts 7 x 60 after the first. With
/// no types the two stand in for each other, which is the fault this fixes.
#[test]
fn under_every_rule_a_typed_step_runs_only_on_its_type() {
    for name in names() {
        let (g, p, mut events) = scenario(&lab(&PAIR), week(8, 60.0, Some("Incubator"), Some("reader ")));
        for (i, e) in events.iter_mut().enumerate() {
            (e.priority, e.deadline, e.tickets, e.period, e.class) = (Some(1), Some(1e5), Some(1), Some(500.0), Some((i % 3) as u8));
        }
        let r = run_local(from_name(name).as_ref(), (g, Parameters { scheduler_type: name.to_string(), ..p }, events));
        assert_sane(&r);
        assert_eq!((minutes_at(&r, "Cytomat"), minutes_at(&r, "Spark")), (vec![60.0], vec![10.0]), "{name}");
        let first = r.at("Cytomat")[0].start;
        assert!(r.at("Cytomat").last().unwrap().start >= first + 7.0 * 60.0, "{name}: one incubator, eight incubations");
    }
    let pooled = run_local(&Fcfs, scenario(&lab(&[("Cytomat", 60.0, None), ("Spark", 10.0, None)]), week(8, 60.0, Some("Incubator"), Some("Reader"))));
    assert!(minutes_at(&pooled, "Spark").contains(&60.0), "a lab with no types is one pool, as it always was");
}

/// A step that names no type runs on any instrument of its class, typed or not.
#[test]
fn an_untyped_step_runs_anywhere_in_its_class() {
    let r = run_local(&Fcfs, scenario(&lab(&PAIR), week(8, 60.0, None, None)));
    assert!(minutes_at(&r, "Spark").contains(&60.0));
}

/// Types a lab does not use change nothing, to the last bit.
#[test]
fn a_lab_with_no_types_runs_as_it_did() {
    let plain = [("A", 60.0, None), ("B", 10.0, None)];
    let json = |needs, reads| serde_json::to_string(&run_local(&Fcfs, scenario(&lab(&plain), week(8, 60.0, needs, reads))).results.experiments).unwrap();
    assert!(json(Some("Incubator"), Some("Reader")) == json(None, None));
}

/// A step left to the instrument's own time is planned on the mean of the instruments that may
/// serve it: 240 on the incubator, where the class's mean, reader included, is 125.
#[test]
fn unstated_minutes_are_the_types_own() {
    let (graph, params, events) = scenario(&lab(&[("Cytomat", 240.0, Some("Incubator")), ("Spark", 10.0, Some("Reader"))]), week(1, 0.0, Some("Incubator"), Some("Reader")));
    let plan = simlab::paths::plan::Plan::from_dag(events[0].dag.as_ref().unwrap(), &graph, &params);
    assert_eq!(plan.steps[0].minutes, 240.0);
    let r = run_local(&Fcfs, (graph, params, events));
    assert_eq!(minutes_at(&r, "Cytomat"), [240.0]);
}

/// The only incubator fails at its first start (3) and is down an hour: its plates wait for IT,
/// though the reader of the same class is idle, and the repair brings them back.
#[test]
fn a_failure_never_sends_a_typed_step_to_another_type() {
    let s = scenario(&lab(&PAIR), week(3, 60.0, Some("Incubator"), Some("Reader")));
    let cytomat = s.0.nodes.iter().find(|n| n.name.as_deref() == Some("Cytomat")).unwrap().id;
    let mut busy = Busy::new(s.0.nodes.len());
    let r = run_on(&Fcfs, s, &mut Failing::new(&mut busy, cytomat, 1));
    assert_eq!((minutes_at(&r, "Cytomat"), minutes_at(&r, "Spark")), (vec![60.0], vec![10.0]));
    assert_eq!((r.results.completed, r.at("Cytomat")[0].start), (3, 63.0));
}

/// Both fail at their first start: the Cytomat at 3 (back at 63), the Spark at 6 (back at 66). The
/// Cytomat's repair is the first in the class, but E1 needs the reader and waits for its own.
#[test]
fn a_repair_offers_only_what_the_repaired_instrument_may_serve() {
    let on = |t: &str| week(1, 20.0, Some(t), Some("Reader")).remove(0);
    let s = scenario(&lab(&PAIR), vec![on("Incubator"), on("Reader")]);
    let id = |n: &str| s.0.nodes.iter().find(|x| x.name.as_deref() == Some(n)).unwrap().id;
    let script = vec![(id("Cytomat"), 1), (id("Spark"), 1)];
    let mut busy = Busy::new(s.0.nodes.len());
    let r = run_on(&Fcfs, s, &mut Failing::each(&mut busy, script));
    let image = r.of(1).into_iter().find(|v| v.end - v.start == 20.0).unwrap();
    assert_eq!((image.instrument.as_deref(), image.start), (Some("Spark"), 66.0));
    assert_eq!(minutes_at(&r, "Cytomat"), [20.0]);
    assert_eq!(r.at("Cytomat")[0].start, 63.0);
}

/// A lab with the class but not the type is refused by name, before any run.
#[test]
fn a_type_the_lab_lacks_is_refused_by_name() {
    let load = |needs, reads| {
        let manifest = lab_manifest::parse(&lab(&PAIR)).unwrap();
        let text = serde_json::json!({ "experiments": week(1, 60.0, needs, reads) }).to_string();
        protocol::scenario(&mut Parameters::default(), &text, Some(&manifest), 1).map(|_| ()).unwrap_err()
    };
    assert_eq!(load(Some("Centrifuge"), None), "experiment 0: step 0 needs a Single/Long \"Centrifuge\", and this lab's Single/Long instruments are Incubator, Reader");
    assert!(load(None, Some("Imager")).starts_with("experiment 0: the measurement needs a Single/Long \"Imager\""));
    assert_eq!(load(Some(" "), None), "experiment 0: step 0: names a blank type");
}
