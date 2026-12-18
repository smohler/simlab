//! A day batch (issue #75): a generated workload submitted at one minute, nothing after. The
//! batch holds the same experiments as the spread week of the same seed, all with one submit
//! time; a run of it is deterministic on every lab and reports its makespan, the minutes from the
//! batch's submission to its last result.

use simlab::demand::{self, DemandEvent};
use simlab::engine::{self, Results};
use simlab::graph::Graph;
use simlab::parameters::Parameters;

fn week(day_batch: Option<f64>) -> Parameters {
    Parameters { total_experiments: 120, day_batch, ..Parameters::default() }
}

/// Everything an experiment is, its submit time and deadline aside.
fn what(e: &DemandEvent) -> serde_json::Value {
    let mut v = serde_json::to_value(e).expect("an event serializes");
    let o = v.as_object_mut().expect("an object");
    o.remove("time");
    o.remove("deadline");
    o.insert("plan".into(), serde_json::to_value(e.dag.as_deref()).expect("a plan serializes"));
    v
}

#[test]
fn a_batch_is_the_spread_weeks_experiments_all_submitted_at_one_minute() {
    let (spread, batch) = (demand::generate(&week(None), 7), demand::generate(&week(Some(300.0)), 7));
    assert_eq!(batch.len(), 120);
    assert!(spread.windows(2).any(|w| w[0].time < w[1].time), "precondition: the spread week spreads");
    assert!(batch.iter().all(|e| e.time == 300.0), "every experiment at minute 300, none after");
    let (a, b): (Vec<_>, Vec<_>) = (spread.iter().map(what).collect(), batch.iter().map(what).collect());
    assert_eq!(a, b, "the same experiments, in the same order");
}

/// The default hours open at 08:00: a batch submitted at minute 0 starts nothing before 480, which
/// is why `--day-batch` with no minute submits it at the first opening.
#[test]
fn a_batch_before_the_opening_waits_for_it() {
    let p = Parameters { fail_rate: 0.0, ..week(Some(0.0)) };
    assert_eq!(p.first_opening(), 480.0);
    let r = run(&Graph::build(&p), &p);
    let first = r.experiments.iter().flat_map(|o| o.path.dots.iter()).map(|d| d.arrivals[0] + d.idles[0]).fold(f64::INFINITY, f64::min);
    assert!(first >= 480.0, "the first visit starts at {first}");
    assert_eq!(r.makespan, Some(r.sim_span), "counted from the submission at 0, the wait included");
}

fn run(graph: &Graph, p: &Parameters) -> Results {
    let rule = simlab::scheduler::from_name(&p.scheduler_type);
    engine::run(graph, p, &demand::generate(p, 11), 11, rule.as_ref())
}

/// Two robot arms carrying every plate of a declared lab.
const ARMS: &str = "\n[[carrier]]\nname = \"Arm\"\nkind = \"robot\"\ncount = 2\n";

/// Each lab with its parameters: the statistical facility, `--simple`, and the declared labs,
/// one of them again with carriers.
fn labs() -> Vec<(String, Graph, Parameters)> {
    let base = Parameters { scheduler_type: "sjf".into(), ..week(Some(480.0)) };
    let mut out = vec![("facility".into(), Graph::build(&base), base.clone()), ("simple".into(), Graph::simple(&base), base.clone())];
    let read = |path: &str| std::fs::read_to_string(path).expect(path);
    let declared = [("small", read("labs/small.toml")), ("large", read("labs/large.toml")), ("small, carried", read("labs/small.toml") + ARMS)];
    for (name, text) in declared {
        let m = lab_manifest::parse(&text).expect(name);
        let mut p = base.clone();
        simlab::graph::lab::apply(&mut p, &m);
        out.push((name.into(), Graph::from_lab(&m, &p).expect(name), p));
    }
    out
}

#[test]
fn a_batch_runs_on_every_lab_deterministically_and_reports_its_makespan() {
    for (name, graph, p) in labs() {
        let r = run(&graph, &p);
        assert_eq!(r.completed, 120, "{name}");
        let moves = r.carriers.as_ref().map_or(0, |c| c.kinds.iter().map(|k| k.moves).sum());
        assert_eq!(moves > 0, name.ends_with("carried"), "{name}: carriers carried the plates, where stated");
        assert!(r.experiments.iter().all(|o| o.requested == 480.0), "{name}: nothing submitted after the batch");
        let last = r.experiments.iter().map(|o| o.finish).fold(0.0, f64::max);
        assert_eq!(r.makespan, Some(last - 480.0), "{name}: submission to the last result");
        assert!(r.makespan.unwrap() >= r.avg_result_time, "{name}: no result is later than the last");
        let again = run(&graph, &p);
        assert_eq!((again.makespan, again.avg_result_time), (r.makespan, r.avg_result_time), "{name}");
    }
}

#[test]
fn a_spread_week_reports_no_makespan() {
    let p = week(None);
    assert_eq!(run(&Graph::build(&p), &p).makespan, None);
}
