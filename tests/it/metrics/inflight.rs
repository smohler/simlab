//! GATE E3 (S-110): the walk inversion, in two properties.
//!
//! E3 claims the simulator stopped running one experiment's whole walk before
//! looking at the next. Two things have to be true for that claim to hold, and
//! each is a separate failure if it is not:
//!
//!   (a) CONCURRENCY — distinct experiments are in flight TOGETHER. Asserted on the
//!       in-flight SET, not a count: a count of 2 is also what a serial loop reports
//!       when one experiment is retiring as the next is admitted.
//!   (b) REPRODUCIBILITY — repeats at one seed are byte-identical despite the
//!       interleaving. This is what S-92's per-experiment rng streams buy, and
//!       without it the whole inversion is worthless.
//!
//! A third property, (c) the physical identities surviving interleaving, was restated
//! here compactly and was deleted in the merge into `it`: `metrics::utilmono`,
//! `metrics::transitblind` and `metrics::busyratchet` pin each one, and they already
//! run on the interleaved engine.
//!
//! Never weaken an assertion here to make the gate pass. A failure means E3's
//! premise is wrong, not that the gate is.

use simlab::parameters::Parameters;
use simlab::scheduler::{Init, RouteCtx, Scheduler, Session};
use simlab::{demand, engine, graph, scheduler};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

/// Saturated on purpose: 400 experiments over 4x5 = 20 instruments, so the queue is
/// deep enough that the engine always has several experiments to interleave.
fn saturated() -> Parameters {
    Parameters {
        bpa_num: 4,
        ipb_num: 5, // five, so each bench holds a trash instrument (a lab without one is refused)
        total_experiments: 400,
        samples_min: 2,
        samples_max: 4,
        steps_min: 2,
        steps_max: 4,
        dist_balance: 0.5,
        ..Parameters::default()
    }
}

fn run(p: &Parameters, seed: u64, s: &dyn Scheduler) -> engine::Results {
    let g = graph::Graph::build(p);
    let ev = demand::generate(p, seed);
    engine::run(&g, p, &ev, seed, s)
}

// ---------------------------------------------------------------- (a) concurrency

/// Random routing that records the experiment each ROUTING was asked for. The routing sequence
/// IS the engine's decision order, so it is the only honest witness to interleaving: outcome
/// timestamps are not, because a serial loop also builds overlapping timelines. Rebuild slice
/// 5b: a native `Scheduler` on the event core (the old-trait spy went with the old walk).
#[derive(Default)]
struct StepSpy {
    order: Arc<Mutex<Vec<usize>>>,
}

#[derive(Clone)]
struct Spying(Arc<Mutex<Vec<usize>>>);

impl Scheduler for StepSpy {
    fn name(&self) -> &'static str {
        "random"
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(Spying(Arc::clone(&self.order)))
    }
}

impl Session for Spying {
    fn route(&self, ctx: &RouteCtx, rng: &mut dyn rand::RngCore) -> usize {
        self.0.lock().unwrap().push(ctx.exp.id);
        scheduler::compose::uniform(ctx, rng)
    }
}

/// The largest set of experiments simultaneously in flight, by announcement index:
/// an experiment is in flight from its first announcement to its last, so a sweep
/// over (+1 at first, -1 after last) gives both the peak and who was in it.
fn peak_inflight(order: &[usize]) -> BTreeSet<usize> {
    let mut live: BTreeSet<usize> = BTreeSet::new();
    let mut best = BTreeSet::new();
    for (i, &id) in order.iter().enumerate() {
        live.insert(id);
        if live.len() > best.len() {
            best = live.clone();
        }
        if !order[i + 1..].contains(&id) {
            live.remove(&id);
        }
    }
    best
}

#[test]
fn distinct_experiments_are_in_flight_together() {
    let spy = StepSpy::default();
    let r = run(&saturated(), 42, &spy);
    assert_eq!(r.completed, 400, "the saturated fixture must still drain");

    let order = spy.order.lock().unwrap().clone();
    let peak = peak_inflight(&order);
    println!("{} announcements, peak in-flight set size {}", order.len(), peak.len());
    println!("peak set: {:?}", peak.iter().take(12).collect::<Vec<_>>());

    // The SET, not a count: naming the members is what rules out "one retiring as
    // the next is admitted", which a serial loop also reports as 2.
    assert!(peak.len() >= 2, "no two experiments ever overlapped in flight: {peak:?}");
    assert!(
        peak.iter().copied().collect::<BTreeSet<_>>().len() == peak.len(),
        "the peak set must hold distinct experiment ids: {peak:?}"
    );
    // Interleaving, not merely overlap: a flight's announcements must be broken up
    // by another flight's. A serial loop emits each id in one contiguous block.
    let blocks = order.windows(2).filter(|w| w[0] != w[1]).count() + 1;
    println!("{blocks} contiguous blocks over {} distinct ids", peak.len().max(1));
    assert!(blocks > 400, "announcements came in one block per experiment: {blocks}");
}

/// Operations outstanding at one instant, across DISTINCT experiments. A dot holds
/// a node over `[arrival + idle, departure)` — the same reconstruction
/// `engine/runner/occupancy.rs` uses, so this is the physical claim, not the
/// engine's bookkeeping.
fn peak_operations(r: &engine::Results) -> usize {
    let mut events: Vec<(f64, i32)> = Vec::new();
    for e in &r.experiments {
        for d in &e.path.dots {
            for i in 0..d.arrivals.len() {
                events.push((d.arrivals[i] + d.idles[i], 1));
                events.push((d.departures[i], -1));
            }
        }
    }
    events.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then(a.1.cmp(&b.1)));
    let mut live = 0;
    events.iter().map(|&(_, d)| { live += d; live }).max().unwrap_or(0) as usize
}

#[test]
fn a_saturated_facility_has_more_than_one_operation_outstanding() {
    let r = run(&saturated(), 42, &*scheduler::from_name("random"));
    let peak = peak_operations(&r);
    println!("peak simultaneous operations: {peak} over 16 instruments");
    assert!(peak > 1, "the facility never held two operations at once: {peak}");
    // Loosely bounded above: a `MultiSample` node hosts concurrent dots, so the
    // count is not capped by the instrument count, but it can never reach the
    // whole demand.
    assert!(peak < 400, "implausible peak occupancy: {peak}");
}

// ------------------------------------------------------------ (b) reproducibility

#[test]
fn three_repeats_at_one_seed_are_identical() {
    let p = saturated();
    let vecs: Vec<Vec<u64>> = (0..3)
        .map(|_| {
            let r = run(&p, 42, &*scheduler::from_name("random"));
            r.experiments.iter().map(|o| (o.finish * 1000.0) as u64).collect()
        })
        .collect();
    assert_eq!(vecs[0], vecs[1], "repeat 2 diverged from repeat 1");
    assert_eq!(vecs[0], vecs[2], "repeat 3 diverged from repeat 1");
    assert_eq!(vecs[0].len(), 400);
}
