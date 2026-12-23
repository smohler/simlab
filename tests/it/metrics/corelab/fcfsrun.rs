//! A full run of the native `fcfs` on a small declared lab, through the core, and the timetable
//! every report reads. The numbers are worked by hand from Kleinrock's FIFO-at-each-station
//! (1975, sec. 1.6) on the lab, not recorded from a run.

use super::lab::{assert_sane, chain, one, run_local, scenario, three};
use simlab::engine::core::{Entry, ExpId, ExpView};
use simlab::scheduler::{Fcfs, Init, Random, Scheduler, Served, Session};
use std::sync::{Arc, Mutex};

/// **Scenario:** [`one`]: one Store, one Centrifuge, one Inc. E0 at 0: incubate 100, spin 10,
/// incubate 100. E1 at 1 and E2 at 2: incubate 100.
///
/// **By hand:** the Store retrieves one plate at a time, 3 min each, so the plates reach Inc at 3
/// (E0), 6 (E1) and 9 (E2). E0 incubates 3-103, then the Centrifuge 103-113, and is back at Inc at
/// 113. At 103 Inc serves the plate that has waited longest, E1 (since 6): 103-203. At 203, E2
/// (since 9) before E0 (since 113): 203-303. Then E0 303-403. The 100-minute visits go
/// [0, 1, 2, 0], and nothing is overtaken.
#[test]
fn fcfs_on_the_core_serves_each_instrument_in_arrival_order() {
    let experiments = vec![chain(0.0, &[("Single/Long", 100.0), ("Multi/Short", 10.0), ("Single/Long", 100.0)], None), chain(1.0, &[("Single/Long", 100.0)], None), chain(2.0, &[("Single/Long", 100.0)], None)];
    let r = run_local(&Fcfs, scenario(&one(), experiments));
    assert_sane(&r);
    let long: Vec<(usize, f64, f64)> = r.at("Inc").iter().filter(|v| v.end - v.start == 100.0).map(|v| (v.experiment_id, v.start, v.end)).collect();
    assert_eq!(long, vec![(0, 3.0, 103.0), (1, 103.0, 203.0), (2, 203.0, 303.0), (0, 303.0, 403.0)]);
    let store: Vec<(usize, f64, f64)> = r.at("Store").iter().take(3).map(|v| (v.experiment_id, v.start, v.end)).collect();
    assert_eq!(store, vec![(0, 0.0, 3.0), (1, 3.0, 6.0), (2, 6.0, 9.0)], "one retrieval at a time, in submission order");
    assert_eq!((r.results.total, r.results.completed), (3, 3));
}

/// Every plate's walk, by instrument: retrieve, its steps, a measurement on Inc (the one
/// measuring instrument), the return. Each measurement follows an incubation on Inc while others
/// wait there, so each plate parks through the Store in between (Q3): E1 at 203 (E2 and E0
/// wait), E2 at 303 (E0 and E1 wait), E0 at 403 (E1 and E2 wait). A park is the Store's 1 min, so
/// E1 is back at 204 and measures 403-408 (Inc's own 5 min), E2 408-413, E0 413-418.
#[test]
fn every_plate_walks_its_plan_and_ends_in_storage() {
    let experiments = vec![chain(0.0, &[("Single/Long", 100.0), ("Multi/Short", 10.0), ("Single/Long", 100.0)], None), chain(1.0, &[("Single/Long", 100.0)], None), chain(2.0, &[("Single/Long", 100.0)], None)];
    let r = run_local(&Fcfs, scenario(&one(), experiments));
    assert_eq!(r.path(1), ["Store", "Inc", "Store", "Inc", "Store"], "retrieve, incubate, park, measure, return");
    assert_eq!(r.path(2), ["Store", "Inc", "Store", "Inc", "Store"]);
    assert_eq!(r.path(0), ["Store", "Inc", "Centrifuge", "Inc", "Store", "Inc", "Store"]);
    let measured: Vec<(usize, f64, f64, f64)> = r.at("Inc").iter().filter(|v| v.end - v.start == 5.0).map(|v| (v.experiment_id, v.arrive, v.start, v.end)).collect();
    assert_eq!(measured, vec![(1, 204.0, 403.0, 408.0), (2, 304.0, 408.0, 413.0), (0, 404.0, 413.0, 418.0)]);
}

/// Native `random` routes uniformly over the up instruments of the class: on three identical
/// incubators, nine one-step experiments use more than one of them, and the run is as sane.
#[test]
fn random_on_the_core_spreads_over_the_class_and_runs_sanely() {
    let experiments = (0..9).map(|i| chain(i as f64, &[("Single/Long", 30.0)], None)).collect();
    let r = run_local(&Random, scenario(&three(), experiments));
    assert_sane(&r);
    let used = ["Inc1", "Inc2", "Inc3"].iter().filter(|n| !r.at(n).is_empty()).count();
    assert!(used > 1, "random sent every incubation to one instrument");
    assert_eq!(r.results.completed, 9);
}

/// The default week (random layout, default failures and disposal) on the core: every
/// experiment finishes and the timetable is physically sane, for both native rules.
#[test]
fn a_default_week_runs_sanely_on_the_core() {
    let params = crate::harness::round_the_clock();
    for rule in [&Fcfs as &dyn Scheduler, &Random] {
        let s = (simlab::graph::Graph::build(&params), params.clone(), simlab::demand::generate(&params, 42));
        let r = run_local(rule, s);
        assert_sane(&r);
        assert_eq!(r.results.completed, params.total_experiments, "{} left work unfinished", rule.name());
    }
}

/// Counts every commit hook, and keeps a timer that fires every 150 minutes.
#[derive(Clone, Default)]
struct Count(Arc<Mutex<[usize; 6]>>, Arc<Mutex<Vec<f64>>>);

impl Scheduler for Count {
    fn name(&self) -> &'static str {
        "count"
    }
    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(self.clone())
    }
}

impl Session for Count {
    fn on_join(&mut self, _e: &ExpView, _now: f64) {
        self.0.lock().unwrap()[0] += 1;
    }
    fn on_admit(&mut self, _e: ExpId, _now: f64) {
        self.0.lock().unwrap()[1] += 1;
    }
    fn on_enqueue(&mut self, _e: &Entry, _at: usize, _x: &ExpView) {
        self.0.lock().unwrap()[2] += 1;
    }
    fn on_start(&mut self, _e: &Entry, _at: usize, _now: f64) {
        self.0.lock().unwrap()[3] += 1;
    }
    fn on_complete(&mut self, _s: &Served) {
        self.0.lock().unwrap()[4] += 1;
    }
    fn on_leave(&mut self, _e: ExpId, _now: f64) {
        self.0.lock().unwrap()[5] += 1;
    }
    fn next_timer(&self) -> Option<f64> {
        Some(self.1.lock().unwrap().last().map_or(150.0, |t| t + 150.0))
    }
    fn on_timer(&mut self, now: f64) {
        self.1.lock().unwrap().push(now);
    }
}

/// Every commit hook reaches the rule, once per thing that happened: each experiment joins,
/// is admitted and leaves once; every service is enqueued, starts and completes once (no
/// failures here). The timer fires on its period while work is left, and the one armed at 300
/// for 450 does not keep the run alive past its last service (the return ending at 419).
#[test]
fn every_commit_hook_fires_once_per_event_and_the_timer_stops_with_the_work() {
    let count = Count::default();
    let experiments = vec![chain(0.0, &[("Single/Long", 100.0), ("Multi/Short", 10.0), ("Single/Long", 100.0)], None), chain(1.0, &[("Single/Long", 100.0)], None), chain(2.0, &[("Single/Long", 100.0)], None)];
    let r = run_local(&count, scenario(&one(), experiments));
    let visits: usize = r.results.experiments.iter().flat_map(|e| &e.path.dots).map(|d| d.arrivals.len()).sum();
    assert_eq!(*count.0.lock().unwrap(), [3, 3, visits, visits, visits, 3], "join, admit, enqueue, start, complete, leave");
    assert_eq!(*count.1.lock().unwrap(), vec![150.0, 300.0]);
    assert_eq!(r.rows.iter().map(|v| v.end).fold(0.0, f64::max), 419.0);
}

/// Work sent to an instrument counts there before it arrives (rebuild slice 5b). Three plates of
/// one experiment are released together for a Single incubation at 9, once the Store has
/// retrieved all three (0-3, 3-6, 6-9), and routed one after another at that instant. Each
/// routing sees the plates already sent: Inc1, Inc2, Inc3 each take one, and all three start at
/// 9. Without the inbound count all three would see Inc1 empty and queue there, 9, 109, 209.
#[test]
fn plates_routed_at_one_instant_see_the_work_already_sent() {
    let step = serde_json::json!({ "kind": "Single/Long", "samples": [0, 1, 2], "deps": [], "duration": 100.0 });
    let r = run_local(&Fcfs, scenario(&three(), vec![serde_json::json!({ "samples": 3, "submit_time": 0.0, "steps": [step] })]));
    let mut incubations: Vec<(String, f64)> = r.of(0).iter().filter(|v| v.end - v.start == 100.0).map(|v| (v.instrument.clone().unwrap_or_default(), v.start)).collect();
    incubations.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(incubations, [("Inc1".to_string(), 9.0), ("Inc2".to_string(), 9.0), ("Inc3".to_string(), 9.0)]);
    assert_sane(&r);
}

/// A stage a file leaves unstated takes the instrument's OWN time, drawn at the visit (rebuild
/// slice 5b keeps the old walk's rule): on an incubator timed uniform(20, 60), four unstated
/// incubations each run a draw from that range, not its 40-minute mean, and a second run at the
/// same seed draws the same four.
#[test]
fn an_unstated_step_runs_a_draw_of_the_instruments_own_time() {
    let lab = r#"
[lab]
name = "drawn"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "storage", processing_time = 1.0 },
  { name = "Centrifuge", capacity = "multi", duration = "short", processing_time = 1.0 },
  { name = "Inc", capacity = "single", duration = "long", processing_time = { distribution = "uniform", min = 20.0, max = 60.0 } },
  { name = "Bin", capacity = "trash" },
]
"#;
    let week = || scenario(lab, (0..4).map(|i| chain(f64::from(i), &[("Single/Long", 0.0)], None)).collect());
    let minutes = |r: &super::lab::Ran| -> Vec<f64> { (0..4).map(|e| r.of(e).iter().find(|v| v.instrument.as_deref() == Some("Inc")).map(|v| v.end - v.start).expect("an incubation")).collect() };
    let (a, b) = (minutes(&run_local(&Fcfs, week())), minutes(&run_local(&Fcfs, week())));
    assert!(a.iter().all(|m| (20.0..=60.0).contains(m)) && a.iter().any(|&m| (m - 40.0).abs() > 1e-9), "{a:?}");
    assert!(a.windows(2).any(|w| w[0] != w[1]), "four draws, not one figure: {a:?}");
    assert_eq!(a, b, "the draws follow the seed");
}
