//! The day as a problem (`scheduler::day_problem`, `planning::Problem`): its operations match the
//! plans the engine carries out, its precedence is the engine's release of a step (the sync
//! included), and a timetable any rule's run produced satisfies every constraint of it
//! (`Problem::check`).

use super::timetable::day;
use simlab::engine::{self, core::Setup};
use simlab::graph::NodeCapacity;
use simlab::planning::{After, Key, Problem, Violation, Visit};
use simlab::scheduler::{self, day_problem, plan_day, Recorder};
use simlab::{parameters::Parameters, protocol};

/// Every rule's failure-free run of a seeded day, recorded, satisfies the day's problem: each
/// operation placed once where it may run, the sequences consistent with the precedence, and
/// every recorded start after its release, its predecessors plus transit, and the entry before
/// it on its instrument.
#[test]
fn every_rules_recorded_day_satisfies_its_problem() {
    for rule in scheduler::names() {
        for seed in [3, 17] {
            let (g, p, ev) = day(rule, seed);
            let plan = plan_day(&g, &p, &ev, seed, &*scheduler::from_name(rule));
            assert_eq!(day_problem(&g, &p, &ev, seed).check(&plan), Ok(()), "{rule} seed {seed}");
        }
    }
}

/// The same over a week whose arrivals are spread out (each retrieval after its submission),
/// on a lab of five benches, where transit between benches counts.
#[test]
fn a_spread_out_week_satisfies_its_problem_too() {
    let p = Parameters { total_experiments: 120, b2b_time: 9.0, i2i_time: 1.5, fail_rate: 0.0, trash_probability: 0.2, ..crate::harness::round_the_clock() };
    let (g, ev) = (simlab::graph::Graph::build(&p), simlab::demand::generate(&p, 5));
    for rule in ["fcfs", "srtf", "edf", "heft", "lottery"] {
        let plan = plan_day(&g, &p, &ev, 5, &*scheduler::from_name(rule));
        let problem = day_problem(&g, &p, &ev, 5);
        assert!(problem.ops.iter().any(|o| o.release > 0.0), "precondition: arrivals are spread");
        assert_eq!(problem.check(&plan), Ok(()), "{rule}");
        let farther = Problem { between: p.b2b_time + 1.0, ..problem.clone() };
        assert!(matches!(farther.check(&plan), Err(Violation::Early { .. })), "{rule}: the check is blind to transit");
        let mut longer = problem.clone();
        longer.ops.iter_mut().flat_map(|o| o.on.iter_mut()).for_each(|(_, m)| *m += 1.0);
        assert!(matches!(longer.check(&plan), Err(Violation::Early { .. })), "{rule}: the check is blind to durations");
    }
}

/// Counts and eligibility, plan by plan: per plate a retrieval and (unless discarded) a return
/// on any storage node; per step one operation per plate on a single-plate class or one per
/// group on a multi-plate class, eligible on exactly the instruments of its class and type, for
/// the plan's minutes on each.
#[test]
fn a_seeded_days_problem_matches_its_plans() {
    let (g, p, ev) = day("fcfs", 9);
    let (problem, plans) = (day_problem(&g, &p, &ev, 9), Setup::new(&g, &p, &ev, 9).plans);
    let mut count = 0;
    for (e, plan) in ev.iter().zip(&plans) {
        let ops = problem.of(e.experiment_id);
        let steps: usize = plan.steps.iter().filter(|s| !s.plates.is_empty()).map(|s| if s.class.capacity == NodeCapacity::MultiSample { 1 } else { s.plates.len() }).sum();
        let kept = plan.plates.iter().filter(|pl| pl.trash_after.is_none()).count();
        assert_eq!(ops.len(), plan.plates.len() + steps + kept, "experiment {}", e.experiment_id);
        count += ops.len();
        for &i in &ops {
            let (key, on) = (problem.ops[i].key, &problem.ops[i].on);
            let may: Vec<(usize, f64)> = match key.visit {
                Visit::Process | Visit::Measure => {
                    let s = &plan.steps[key.step as usize];
                    g.nodes.iter().filter(|n| n.traits == s.class && n.serves(s.instrument_type.as_deref())).map(|n| (n.id, plan.minutes_on(key.step as usize, n.id, &g, &p))).collect()
                }
                _ => g.nodes.iter().filter(|n| n.traits == simlab::graph::STORAGE_TRAITS).map(|n| (n.id, on[0].1)).collect(),
            };
            assert_eq!(on, &may, "{key:?}");
        }
    }
    assert_eq!(count, problem.ops.len());
}

const LAB: &str = r#"
[transit]
within_bench = 1.0
between_benches = 10.0
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "single", duration = "short", processing_time = 2.0 },
  { name = "Incu1", capacity = "single", duration = "long", processing_time = 5.0 },
  { name = "Bin", capacity = "trash" },
]
[[bench]]
name = "B"
instruments = [
  { name = "Incu2", capacity = "single", duration = "long", processing_time = 5.0 },
]
"#;

/// Two plates: step 0 incubates plate 0, step 1 both (after step 0), then both are read.
fn two_plates() -> (simlab::graph::Graph, Parameters, Vec<simlab::demand::DemandEvent>) {
    let steps = serde_json::json!([
        { "kind": "incubate", "samples": [0], "deps": [], "duration": 5.0 },
        { "kind": "incubate", "samples": [0, 1], "deps": [0], "duration": 4.0 },
    ]);
    let file = crate::harness::file(vec![serde_json::json!({ "samples": 2, "submit_time": 0.0, "steps": steps, "measure_min": 3.0 })]);
    let mut p = crate::harness::params("fcfs");
    let manifest = lab_manifest::parse(LAB).expect("lab");
    let (g, ev) = protocol::scenario(&mut p, &file, Some(&manifest), 1).expect("scenario");
    (g, p, ev)
}

fn op(problem: &Problem, step: u16, visit: Visit, plate: u16) -> usize {
    problem.index()[&Key { exp: 0, step, visit, plate: Some(plate) }]
}

fn sorted(mut v: Vec<After>) -> Vec<(usize, bool)> {
    v.sort_by_key(|a| a.op);
    v.into_iter().map(|a| (a.op, a.travel)).collect()
}

/// Step 1 is released for both plates at once, when plate 0's step 0 is done AND plate 1 is
/// retrieved. So plate 1's step-1 operation follows plate 0's step 0 (the sync, no transit: it
/// does not carry plate 0) and plate 1's retrieval (with the transit from storage); plate 0's
/// follows its own step 0 (with transit) and plate 1's retrieval (the sync).
#[test]
fn a_step_follows_the_chain_of_every_one_of_its_plates() {
    let (g, p, ev) = two_plates();
    let problem = day_problem(&g, &p, &ev, 1);
    let (r1, a) = (op(&problem, 0, Visit::Retrieve, 1), op(&problem, 0, Visit::Process, 0));
    let (b0, b1) = (op(&problem, 1, Visit::Process, 0), op(&problem, 1, Visit::Process, 1));
    assert_eq!(sorted(problem.ops[b1].after.clone()), sorted(vec![After { op: r1, travel: true }, After { op: a, travel: false }]));
    assert_eq!(sorted(problem.ops[b0].after.clone()), sorted(vec![After { op: a, travel: true }, After { op: r1, travel: false }]));
    let incus: Vec<usize> = problem.ops[a].on.iter().map(|&(n, _)| n).collect();
    assert_eq!(incus.len(), 2, "both incubators may serve it");
    assert_eq!((problem.transit(incus[0], incus[1]), problem.transit(incus[0], incus[0])), (10.0, 0.0));
    let rule = scheduler::from_name("fcfs");
    let recorder = Recorder::new(&*rule);
    assert_eq!(engine::run(&g, &p, &ev, 1, &recorder).completed, 1);
    assert_eq!(problem.check(&recorder.timetable()), Ok(()));
}
