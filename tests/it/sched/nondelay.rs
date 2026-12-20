//! `planned-nd:<planner>` and `reinserted-nd:<planner>`: a plan followed as `planned:` and
//! `reinserted:` follow it (its routing, its admission order, each instrument's order), repaired
//! as they repair it, but NON-DELAY: no instrument idles while a plate waits in its queue. A free
//! instrument serves the entry its plan serves next if it is there; else one the plan does not
//! hold there; else the waiting one that comes first in its sequence.

use super::timetable::day;
use crate::harness::{self, file};
use simlab::engine::{self, Results};
use simlab::graph::Graph;
use simlab::planning::{Planned, Timetable};
use simlab::scheduler::{self, Recorder, Scheduler};
use std::collections::BTreeMap;

const FORMS: [&str; 2] = ["planned-nd:", "reinserted-nd:"];

/// `rule`'s run of the day with no failures, and the timetable it produced.
fn run(rule: &dyn Scheduler, name: &str, seed: u64) -> (Results, Timetable) {
    let (g, p, ev) = day(name, seed);
    let recorder = Recorder::new(rule);
    (engine::run(&g, &p, &ev, seed, &recorder), recorder.timetable())
}

/// Everything a run did: each instrument's starts in order, the admission order, the outcomes.
fn did(r: &(Results, Timetable)) -> (BTreeMap<usize, Vec<Planned>>, Vec<usize>, String) {
    let outcomes = serde_json::to_string(&r.0.experiments).expect("outcomes serialize");
    (r.1.sequences.clone(), r.1.admission.clone(), outcomes)
}

/// With no failures a rule's plan is its own day, and no rule leaves an instrument idle with a
/// plate waiting, so following the plan non-delay serves exactly what the plan says, when it says.
#[test]
fn with_no_failures_the_non_delay_follower_reproduces_every_rules_run() {
    for name in scheduler::names() {
        let own = run(&*scheduler::from_name(name), name, 21);
        assert_eq!(own.0.completed, 150, "{name}: precondition, the day finishes");
        for form in FORMS {
            let rule = scheduler::try_from_name(&format!("{form}{name}")).expect("a non-delay form");
            assert_eq!(rule.name(), format!("{form}{name}"));
            assert_eq!(rule.needs(), scheduler::from_name(name).needs(), "{form}{name} reads what its planner reads");
            assert!(did(&own) == did(&run(&*rule, name, 21)), "{form}{name}: did not reproduce {name}'s run");
        }
    }
}

/// A non-delay name is its repair's form, non-delay; re-planning has none, and a form is never
/// nested in another.
#[test]
fn a_non_delay_name_is_a_planner_a_repair_and_non_delay() {
    use scheduler::Repair;
    let form = |n: &str| scheduler::Form::of(n).expect("a form").expect("resolves");
    let forms = ["planned:srtf", "planned-nd:srtf", "reinserted:srtf", "reinserted-nd:srtf"].map(|n| (form(n).repair, form(n).nondelay));
    assert_eq!(forms, [(Repair::Shift, false), (Repair::Shift, true), (Repair::Insert, false), (Repair::Insert, true)]);
    assert_eq!(form("reinserted-nd:edf").planner.name(), "edf");
    for bad in ["replanned-nd:srtf", "planned-nd:nosuch", "planned-nd:planned:srtf", "reinserted-nd:planned-nd:srtf", "planned:planned-nd:srtf"] {
        assert!(scheduler::try_from_name(bad).is_err(), "{bad}");
    }
}

/// One incubator, `Inc` (60 minutes), and a reader, one minute from the Store and each other. X
/// is submitted at 0 and Y at 30, one incubation each; a plate is out of the Store and at Inc
/// four minutes after its submission (a retrieval of three, a trip of one). fcfs plans Inc as
/// [X, Y]: X from 4 to 64, Y from 64 to 124 (there at 34, it waits for X). The plan is turned
/// round to [Y, X]. Followed as it is, Inc idles with X waiting from 4 until Y comes at 34, then
/// serves Y from 34 to 94 and X from 94. Followed non-delay it serves X as it comes, at 4, and Y
/// at 64, when X is done: fcfs's own day.
#[test]
fn waiting_idles_the_instrument_and_non_delay_serves_the_plate_that_waits() {
    let (g, p, events) = typed_day(&[("Inc", "Incubator", 60.0), ("Rd", "Reader", 10.0)], &[0.0, 30.0], 0.0);
    let inc = node(&g, "Inc");
    let mut plan = scheduler::plan_day(&g, &p, &events, 5, &*scheduler::from_name("fcfs"));
    assert_eq!(starts(&plan, inc), [(0, 4.0), (1, 64.0)], "precondition: fcfs's plan");
    plan.sequences.get_mut(&inc).expect("Inc's sequence").reverse();
    let followed = |name: &str| {
        let form = scheduler::Form::of(name).expect("a form").expect("resolves");
        let rule = form.following(plan.clone());
        let recorder = Recorder::new(&*rule);
        assert_eq!(engine::run(&g, &p, &events, 5, &recorder).completed, 2, "{name}");
        starts(&recorder.timetable(), inc)
    };
    assert_eq!(followed("planned:fcfs"), [(1, 34.0), (0, 94.0)], "waiting for Y");
    assert_eq!(followed("reinserted:fcfs"), [(1, 34.0), (0, 94.0)], "waiting for Y");
    assert_eq!(followed("planned-nd:fcfs"), [(0, 4.0), (1, 64.0)], "X served as it comes");
    assert_eq!(followed("reinserted-nd:fcfs"), [(0, 4.0), (1, 64.0)], "X served as it comes");
}

/// Two incubators (type Incubator, 60 minutes) and a reader (type Reader, 10 minutes), all of
/// one class, so only their types keep them apart; they fail often and long, and the reader
/// meets plates out of its planned order. Under both non-delay forms, whatever an instrument
/// serves out of that order, every visit to an incubator is an incubation and every visit to the
/// reader a reading.
#[test]
fn non_delay_never_starts_an_entry_on_an_instrument_of_another_type() {
    let kinds = [("Cyt1", "Incubator", 60.0), ("Cyt2", "Incubator", 60.0), ("Spark", "Reader", 10.0)];
    let submits: Vec<f64> = (0..24).map(|i| f64::from(i) * 7.0).collect();
    let (g, p, events) = typed_day(&kinds, &submits, 0.3);
    let mut differ = [0, 0];
    for rule in ["fcfs", "srtf", "ldr"] {
        let mut served = Vec::new();
        for form in ["planned:", "planned-nd:", "reinserted:", "reinserted-nd:"] {
            let r = engine::run(&g, &p, &events, 5, &*scheduler::try_from_name(&format!("{form}{rule}")).expect("a form"));
            assert_eq!(r.completed, 24, "{form}{rule}");
            let rows = simlab::report::schedule::rows(&r, &g);
            for v in rows.iter().filter_map(|v| Some((v.instrument.as_deref()?, v.end - v.start))) {
                let minutes = kinds.iter().find(|k| k.0 == v.0).map(|k| k.2);
                assert!(minutes.is_none_or(|m| m == v.1), "{form}{rule}: {} served a visit of {} minutes", v.0, v.1);
            }
            served.push(rows.iter().map(|v| (v.instrument.clone(), v.start)).collect::<Vec<_>>());
        }
        differ[0] += usize::from(served[0] != served[1]);
        differ[1] += usize::from(served[2] != served[3]);
    }
    assert!(differ[0] > 0 && differ[1] > 0, "precondition: non-delay changed the days ({differ:?})");
}

/// A one-bench lab of a Store, `kinds` (name, type, minutes; each single, long) and a Bin; one
/// experiment per entry of `submits`, an incubation on the first kind's type then a reading on
/// the last's, failing at `rate` for 120 minutes. Round the clock.
fn typed_day(kinds: &[(&str, &str, f64)], submits: &[f64], rate: f64) -> (Graph, simlab::parameters::Parameters, Vec<simlab::demand::DemandEvent>) {
    let row = |(n, t, m): &(&str, &str, f64)| format!("  {{ name = \"{n}\", capacity = \"single\", duration = \"long\", type = \"{t}\", processing_time = {m:?} }},\n");
    let rows: String = kinds.iter().map(row).collect();
    let head = "[lab]\nname = \"typed\"\n[transit]\nwithin_bench = 1.0\nbetween_benches = 1.0\n[[bench]]\nname = \"A\"\ninstruments = [\n";
    let lab = format!("{head}  {{ name = \"Store\", capacity = \"single\", duration = \"short\", processing_time = 1.0 }},\n{rows}  {{ name = \"Bin\", capacity = \"trash\" }},\n]\n");
    let (first, last) = (kinds[0], kinds[kinds.len() - 1]);
    let step = serde_json::json!({ "kind": "incubate", "samples": [0], "deps": [], "duration": first.2, "type": first.1 });
    let one = |t: &f64| serde_json::json!({ "samples": 1, "submit_time": t, "steps": [step], "measure_min": last.2, "measure_type": last.1 });
    let mut p = harness::params("fcfs");
    let manifest = lab_manifest::parse(&lab).expect("the lab");
    let (g, events) = simlab::protocol::scenario(&mut p, &file(submits.iter().map(one).collect()), Some(&manifest), 5).expect("the day");
    (p.fail_rate, p.downtime) = (rate, 120.0);
    (g, p, events)
}

fn node(g: &Graph, name: &str) -> usize {
    g.nodes.iter().position(|n| n.name.as_deref() == Some(name)).unwrap_or_else(|| panic!("no node {name}"))
}

/// `node`'s entries in `plan`, as (experiment, start).
fn starts(plan: &Timetable, node: usize) -> Vec<(usize, f64)> {
    plan.sequence(node).iter().map(|e| (e.key.exp, e.start.unwrap_or(f64::NAN))).collect()
}
