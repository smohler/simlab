//! Conservation (rebuild slice 5b): whatever a rule decides, the event core's record of a run is
//! physically possible and adds up to the plan. Three properties, read off the recorded stamps
//! against each experiment's own plan (`Plan::from_dag`), never off the engine's bookkeeping:
//!
//! 1. **No double booking.** On every instrument but a chute, two services never overlap, except
//!    one group's plates served together by a Multi instrument (same experiment, same span).
//! 2. **No start before ready.** No visit starts before its plate arrived there, a plate's visits
//!    follow one another in time, and no step starts before every step it depends on has ended.
//! 3. **Every planned visit performed or reported.** Each plate is retrieved, visits exactly its
//!    own plan steps in order, each on an instrument of that step's class, and ends in storage or
//!    a chute; the Q3 storage passes (parks) are the only extra visits, and every planned visit
//!    missing from the record is counted in `Results.abandoned`.
//!
//! Run under the two native rules and two old rules behind the adapter, at several seeds, on a
//! contended 4x5 facility with failures on and a widened workload (multi-plate, multi-step plans,
//! Multi groups, disposal), so every branch of the core (queues, parks, failures, reroutes, owed
//! slots) is exercised.

use simlab::graph::{Graph, NodeCapacity, STORAGE_TRAITS, TRASH_TRAITS};
use simlab::parameters::Parameters;
use simlab::paths::DotPath;
use simlab::paths::plan::Plan;
use simlab::{demand, engine, scheduler};

const RULES: [&str; 4] = ["fcfs", "random", "edf", "heft"];

fn contended() -> Parameters {
    Parameters {
        bpa_num: 4,
        ipb_num: 5, // five, so each bench holds a trash instrument (a lab without one is refused)
        total_experiments: 300,
        samples_min: 1,
        samples_max: 4,
        steps_min: 1,
        steps_max: 4,
        fail_rate: 0.05,
        storage_capacity: 6,
        ..Parameters::default()
    }
}

/// One recorded visit: where, and its arrival, start and end.
#[derive(Debug, Clone, Copy)]
struct Stamp {
    node: usize,
    arrive: f64,
    start: f64,
    end: f64,
}

fn stamps(d: &DotPath) -> Vec<Stamp> {
    (0..d.arrivals.len()).map(|i| Stamp { node: d.steps[i], arrive: d.arrivals[i], start: d.arrivals[i] + d.idles[i], end: d.departures[i] }).collect()
}

/// Every rule, every seed: the run and the facility it ran on.
fn runs() -> Vec<(String, Graph, Parameters, Vec<demand::DemandEvent>, engine::Results)> {
    let mut out = Vec::new();
    for rule in RULES {
        for seed in [3, 11] {
            let p = Parameters { scheduler_type: rule.to_string(), ..contended() };
            let g = Graph::build(&p);
            let ev = demand::generate(&p, seed);
            let r = engine::run(&g, &p, &ev, seed, &*scheduler::from_name(rule));
            out.push((format!("{rule} seed {seed}"), g, p, ev, r));
        }
    }
    out
}

#[test]
fn no_instrument_serves_two_services_at_once() {
    for (label, g, _, _, r) in runs() {
        let mut spans: Vec<(usize, f64, f64, usize)> = Vec::new();
        for o in &r.experiments {
            for d in &o.path.dots {
                let held = stamps(d).into_iter().filter(|s| g.nodes[s.node].traits.capacity != NodeCapacity::Trash && s.end > s.start);
                spans.extend(held.map(|s| (s.node, s.start, s.end, o.path.experiment_id)));
            }
        }
        spans.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        for w in spans.windows(2).filter(|w| w[0].0 == w[1].0) {
            let together = w[0].3 == w[1].3 && w[0].1 == w[1].1 && w[0].2 == w[1].2;
            assert!(w[1].1 >= w[0].2 || together, "{label}: node {} double-booked: {:?} and {:?}", w[0].0, w[0], w[1]);
        }
    }
}

#[test]
fn nothing_starts_before_it_is_ready() {
    for (label, g, p, ev, r) in runs() {
        for o in &r.experiments {
            for d in &o.path.dots {
                let s = stamps(d);
                assert!(s.iter().all(|v| v.start >= v.arrive && v.end >= v.start), "{label}: a visit out of order: {s:?}");
                assert!(s.windows(2).all(|w| w[1].arrive >= w[0].end), "{label}: a plate was in two places: {s:?}");
            }
            let plan = plan_of(&ev, o.path.experiment_id, &g, &p);
            let by_step = step_visits(&o.path.dots, &plan);
            for (i, step) in plan.steps.iter().enumerate() {
                let start = by_step[i].iter().map(|v| v.start).fold(f64::INFINITY, f64::min);
                for &dep in &step.deps {
                    let done = by_step[dep as usize].iter().map(|v| v.end).fold(f64::NEG_INFINITY, f64::max);
                    assert!(start >= done, "{label}: E{} step {i} started at {start} before step {dep} ended at {done}", o.path.experiment_id);
                }
            }
        }
    }
}

#[test]
fn every_planned_visit_is_performed_or_reported() {
    for (label, g, p, ev, r) in runs() {
        let (mut planned, mut performed) = (0, 0);
        for o in &r.experiments {
            let plan = plan_of(&ev, o.path.experiment_id, &g, &p);
            for d in &o.path.dots {
                let s = stamps(d);
                let home = d.steps[0];
                assert_eq!(g.nodes[home].traits, STORAGE_TRAITS, "{label}: a plate's first visit is not storage");
                let end = s.last().expect("a plate with no visit").node;
                let ends_right = if d.trashed { g.nodes[end].traits == TRASH_TRAITS } else { end == home };
                assert!(ends_right, "{label}: E{} plate {} ends at node {end}", o.path.experiment_id, d.dot_id);
                let steps: Vec<usize> = (0..plan.steps.len()).filter(|&i| plan.steps[i].plates.contains(&(d.dot_id as u16))).collect();
                let middle: Vec<Stamp> = s[1..s.len() - 1].iter().copied().filter(|v| v.node != home).collect();
                assert!(middle.len() <= steps.len(), "{label}: E{} plate {} made more visits than planned", o.path.experiment_id, d.dot_id);
                planned += steps.len() + 2;
                performed += middle.len() + 2;
                if middle.len() == steps.len() {
                    for (v, &i) in middle.iter().zip(&steps) {
                        assert_eq!(g.nodes[v.node].traits, plan.steps[i].class, "{label}: E{} plate {} step {i} on the wrong class", o.path.experiment_id, d.dot_id);
                    }
                }
            }
        }
        assert_eq!(planned - performed, r.abandoned, "{label}: {planned} planned visits, {performed} performed, {} reported abandoned", r.abandoned);
        assert!(r.completed == ev.len() && !r.failures.is_empty(), "{label}: precondition: every experiment finished, with failures on");
    }
}

fn plan_of(ev: &[demand::DemandEvent], id: usize, g: &Graph, p: &Parameters) -> Plan {
    let e = ev.iter().find(|e| e.experiment_id == id).expect("the event");
    Plan::from_dag(e.dag.as_deref().expect("every event carries its plan"), g, p)
}

/// Each plan step's recorded visits: a plate's non-park middle visits are its steps in order.
/// A plate missing a visit (abandoned) contributes none, so the step's figures stay physical.
fn step_visits(dots: &[DotPath], plan: &Plan) -> Vec<Vec<Stamp>> {
    let mut out = vec![Vec::new(); plan.steps.len()];
    for d in dots {
        let s = stamps(d);
        let home = d.steps[0];
        let middle: Vec<Stamp> = s[1..s.len() - 1].iter().copied().filter(|v| v.node != home).collect();
        let steps: Vec<usize> = (0..plan.steps.len()).filter(|&i| plan.steps[i].plates.contains(&(d.dot_id as u16))).collect();
        if middle.len() == steps.len() {
            middle.iter().zip(&steps).for_each(|(v, &i)| out[i].push(*v));
        }
    }
    out
}
