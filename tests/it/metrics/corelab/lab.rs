//! Declared labs and experiment files, run through the CORE (not `engine::run`), and the
//! timetable read back exactly as every report reads it (`report::schedule::rows`).
//!
//! The labs are one bench with zero transit and constant times, as the textbook suites write
//! them, so every expected number is plain arithmetic: a retrieval is 3 min (2 min staging plus
//! the Store's own 1), a return 1 min, a measurement the measuring instrument's own time.

use simlab::demand::DemandEvent;
use simlab::engine::core::{run, Setup};
use simlab::engine::Results;
use simlab::graph::Graph;
use simlab::parameters::Parameters;
use simlab::paths::Busy;
use simlab::report::schedule::{rows, Row};
use simlab::scheduler::Scheduler;
use simlab::transport::{Devices, Local, Virtual};

/// One bench, zero transit, `(name, capacity, duration, processing_time)` per instrument,
/// and the trash every lab must have.
pub fn lab(instruments: &[(&str, &str, &str, f64)]) -> String {
    let row = |(n, c, d, t): &(&str, &str, &str, f64)| format!("  {{ name = \"{n}\", capacity = \"{c}\", {}processing_time = {t:?} }},", duration(d));
    let rows: Vec<String> = instruments.iter().map(row).collect();
    let head = "[lab]\nname = \"core\"\n[transit]\nwithin_bench = 0.0\nbetween_benches = 0.0\n";
    format!("{head}[[bench]]\nname = \"A\"\ninstruments = [\n{}\n  {{ name = \"Bin\", capacity = \"trash\" }},\n]\n", rows.join("\n"))
}

/// `duration = "<d>", `, or nothing for an instrument that takes none (storage: `d` is empty).
pub fn duration(d: &str) -> String {
    if d.is_empty() { String::new() } else { format!("duration = \"{d}\", ") }
}

pub const STORE: (&str, &str, &str, f64) = ("Store", "storage", "", 1.0);
pub const CENTRIFUGE: (&str, &str, &str, f64) = ("Centrifuge", "multi", "short", 1.0);

/// One Store, one Centrifuge and ONE incubator `Inc`, also the only measuring instrument.
pub fn one() -> String {
    lab(&[STORE, CENTRIFUGE, ("Inc", "single", "long", 5.0)])
}

/// One Store, one Centrifuge and three identical incubators.
pub fn three() -> String {
    lab(&[STORE, CENTRIFUGE, ("Inc1", "single", "long", 5.0), ("Inc2", "single", "long", 5.0), ("Inc3", "single", "long", 5.0)])
}

/// A one-plate chain of `(kind, minutes)` steps submitted at `submit`; `max_wait` on every step
/// when given (time-sensitive).
pub fn chain(submit: f64, steps: &[(&str, f64)], max_wait: Option<f64>) -> serde_json::Value {
    let step = |(i, (kind, d)): (usize, &(&str, f64))| {
        let deps: Vec<usize> = if i == 0 { vec![] } else { vec![i - 1] };
        let mut s = serde_json::json!({ "kind": kind, "samples": [0], "deps": deps, "duration": d });
        if let Some(w) = max_wait {
            s["max_wait"] = w.into();
        }
        s
    };
    serde_json::json!({ "samples": 1, "submit_time": submit, "steps": steps.iter().enumerate().map(step).collect::<Vec<_>>() })
}

/// The facility, its parameters (no failures) and the week a lab and an experiments file declare.
pub fn scenario(lab: &str, experiments: Vec<serde_json::Value>) -> (Graph, Parameters, Vec<DemandEvent>) {
    let mut p = Parameters { fail_rate: 0.0, trash_probability: 0.0, ..crate::harness::round_the_clock() };
    let manifest = lab_manifest::parse(lab).unwrap_or_else(|e| panic!("lab: {e}"));
    let text = serde_json::json!({ "experiments": experiments }).to_string();
    let (graph, events) = simlab::protocol::scenario(&mut p, &text, Some(&manifest), 42).unwrap_or_else(|e| panic!("scenario: {e}"));
    (graph, p, events)
}

/// A finished core run and its timetable.
pub struct Ran {
    pub graph: Graph,
    pub results: Results,
    pub rows: Vec<Row>,
}

impl Ran {
    /// Every visit to `name`, in start order.
    pub fn at(&self, name: &str) -> Vec<&Row> {
        let mut v: Vec<&Row> = self.rows.iter().filter(|r| r.instrument.as_deref() == Some(name)).collect();
        v.sort_by(|a, b| a.start.total_cmp(&b.start));
        v
    }

    /// Every visit of `experiment`, in start order.
    pub fn of(&self, experiment: usize) -> Vec<&Row> {
        let mut v: Vec<&Row> = self.rows.iter().filter(|r| r.experiment_id == experiment).collect();
        v.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.end.total_cmp(&b.end)));
        v
    }

    /// The instruments `experiment` used, by name, in start order.
    pub fn path(&self, experiment: usize) -> Vec<String> {
        self.of(experiment).iter().map(|r| r.instrument.clone().unwrap_or_default()).collect()
    }
}

/// `rule` over the scenario on the core, against `devices`.
pub fn run_on(rule: &dyn Scheduler, scenario: (Graph, Parameters, Vec<DemandEvent>), devices: &mut dyn Devices) -> Ran {
    let (graph, params, events) = scenario;
    let setup = Setup::new(&graph, &params, &events, 42);
    let results = run(&setup, rule, devices, &mut Virtual::default());
    let rows = rows(&results, &graph);
    Ran { graph, results, rows }
}

/// `rule` over the scenario on the core, in process.
pub fn run_local(rule: &dyn Scheduler, scenario: (Graph, Parameters, Vec<DemandEvent>)) -> Ran {
    let mut busy = Busy::new(scenario.0.nodes.len());
    run_on(rule, scenario, &mut Local::new(&mut busy))
}

/// Physical sanity of any timetable: no visit starts before it arrived or ends before it
/// started; no two visits overlap on one instrument, except that a Multi instrument serves one
/// group's plates together and a chute has no queue (disposal is instantaneous, S-139); and
/// every plate starts at storage and ends there or in a chute.
pub fn assert_sane(r: &Ran) {
    for row in &r.rows {
        assert!(row.start >= row.arrive && row.end >= row.start, "a visit out of order: {row:?}");
    }
    let held = r.graph.nodes.iter().filter(|n| n.traits.capacity != simlab::graph::NodeCapacity::Trash);
    held.for_each(|n| assert_exclusive(r, n.id));
    r.results.experiments.iter().flat_map(|e| &e.path.dots).for_each(|d| assert_ends(r, d));
}

/// One service at a time on `node` (a group's plates share one).
fn assert_exclusive(r: &Ran, node: usize) {
    let mut v: Vec<&Row> = r.rows.iter().filter(|x| x.node == node && x.end > x.start).collect();
    v.sort_by(|a, b| a.start.total_cmp(&b.start));
    for w in v.windows(2) {
        let together = w[0].experiment_id == w[1].experiment_id && w[0].start == w[1].start && w[0].end == w[1].end;
        assert!(w[1].start >= w[0].end || together, "two visits overlap on node {node}: {:?} and {:?}", w[0], w[1]);
    }
}

fn assert_ends(r: &Ran, dot: &simlab::paths::DotPath) {
    let storage = |n: Option<&usize>| n.is_some_and(|&n| r.graph.nodes[n].traits == simlab::graph::STORAGE_TRAITS);
    let ok = storage(dot.steps.first()) && (dot.trashed || storage(dot.steps.last()));
    assert!(ok, "a plate of experiment {} does not start and end at storage", dot.experiment_id);
}
