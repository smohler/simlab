//! Reroute latency (S-73): the interval from a failure being reported to the
//! alternate device actually starting the work.
//!
//! Reported for both transports, and the same definition on each — that is the
//! point. `local` knows instantly that an instrument is down, so its latency is the
//! STRUCTURAL part alone: the hop to the alternate bench, plus whatever the dot
//! queues there. `cloud` pays that too and adds discovery (patience expiring, the
//! next poll landing), which is why S-74 can read the difference as discovery cost.
//!
//! So the check line's "`local`'s is ~0 by construction" is a premise error: a
//! reroute in one process still costs a hop, and the figure below is measured at
//! roughly one. Zero would mean the dot teleported.
//!
//! The mechanism is `helpers::note_reroute_start`, called by each leg right after
//! its dispatch. Measuring it in the walk rather than reconstructing it from the
//! stamps afterwards is deliberate: the stamps cannot say which visit answered
//! which failure, and a sibling dot starting sooner would understate it.

use simlab::parameters::Parameters;
use simlab::{demand, engine, graph, scheduler};

/// Failures at every visit, so the run is nothing but reroutes. `downtime` is short
/// relative to the hop so a rerouted dot is not merely waiting out the alternate's
/// own downtime.
fn config(hop: f64) -> Parameters {
    Parameters {
        bpa_num: 4,
        ipb_num: 6,
        total_experiments: 40,
        samples_min: 1,
        samples_max: 3,
        steps_min: 2,
        steps_max: 4,
        dist_balance: 0.5,
        fail_rate: 0.5,
        downtime: 5.0,
        i2i_time: hop,
        b2b_time: hop * 2.0,
        ..Parameters::default()
    }
}

fn measure(hop: f64) -> (usize, f64) {
    let p = config(hop);
    let g = graph::Graph::build(&p);
    let ev = demand::generate(&p, 7);
    let s = scheduler::from_name(&p.scheduler_type);
    let r = engine::run(&g, &p, &ev, 7, &*s);
    let answered = r.failures.iter().filter(|f| f.latency.is_some()).count();
    (answered, r.avg_reroute_latency().expect("a run full of reroutes has a latency"))
}

/// The floor is the cheapest hop the facility has: a reroute is at minimum a trip to
/// another instrument of the same traits.
#[test]
fn a_local_reroute_costs_at_least_the_hop_to_the_alternate() {
    let hop = 3.0;
    let (answered, latency) = measure(hop);
    assert!(answered > 10, "only {answered} reroutes answered — fixture is not exercising it");
    assert!(latency >= hop, "latency {latency} is under one {hop}-minute hop");
}

/// Nothing rerouted means nothing to report — `None`, not a zero that reads as an
/// instant reroute.
#[test]
fn a_run_without_failures_reports_no_latency() {
    let p = Parameters { fail_rate: 0.0, total_experiments: 20, ..config(2.0) };
    let g = graph::Graph::build(&p);
    let ev = demand::generate(&p, 7);
    let s = scheduler::from_name(&p.scheduler_type);
    let r = engine::run(&g, &p, &ev, 7, &*s);
    assert_eq!(r.rerouted, 0);
    assert_eq!(r.avg_reroute_latency(), None);
}
