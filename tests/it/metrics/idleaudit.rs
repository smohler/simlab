//! Audit: does `idle_time` account for every wait a dot actually experienced?
//!
//! `exec_eff = 100 - mean(idle_time / total_visit_time)` where `total_visit_time`
//! is `sum(departure - arrival)` over node visits. For that ratio to mean
//! "fraction of standing time spent queueing", every visit must satisfy
//!
//!     departure - arrival == processing + idle
//!
//! and the idle part must have been ADDED to `dot.idle_time`. `visit()` does
//! both. `visit_passive()` computes `start = arrive.max(busy[node])` — it waits
//! exactly like `visit()` — but `update_dot_passive()` never touches
//! `idle_time`, so that wait enters the denominator and never the numerator.
//!
//! Measures the gap directly rather than asserting a formula: total standing
//! time minus the processing time that could possibly have been drawn. Any
//! excess is queueing, and it should all be in `idle_time`.

use simlab::parameters::Parameters;
use simlab::{demand, engine, graph, scheduler};

/// A load high enough that nodes genuinely contend, so unrecorded waits show up.
fn contended() -> Parameters {
    Parameters {
        bpa_num: 4,
        ipb_num: 4,
        total_experiments: 200,
        samples_min: 2,
        samples_max: 4,
        steps_min: 2,
        steps_max: 4,
        dist_balance: 0.5,
        trash_probability: 0.0, // the 4x4 layout holds no trash
        ..Parameters::default()
    }
}

/// Standing time (arrival to departure, summed over visits) against recorded
/// idle, per dot. Processing time is bounded above by the largest configured
/// node mean times the visit count, so standing time in excess of that bound is
/// necessarily queueing — and must appear in `idle_time`.
#[test]
fn recorded_idle_accounts_for_observed_waiting() {
    let p = contended();
    let g = graph::Graph::build(&p);
    let ev = demand::generate(&p, 42);
    let s = scheduler::from_name(&p.scheduler_type);
    let r = engine::run(&g, &p, &ev, 42, &*s);

    // Largest per-visit processing time the config can draw, plus staging.
    let max_proc = [
        p.storage_time.mean(),
        p.single_short_time.mean(),
        p.single_long_time.mean(),
        p.multi_short_time.mean(),
        p.multi_long_time.mean(),
    ]
    .iter()
    .fold(0.0f64, |a, &b| a.max(b))
        + simlab::paths::STAGING_TIME;

    let mut unrecorded = 0.0;
    let mut standing = 0.0;
    for e in &r.experiments {
        for dot in &e.path.dots {
            let visits = dot.arrivals.len();
            let stand: f64 = dot
                .arrivals
                .iter()
                .zip(dot.departures.iter())
                .map(|(a, d)| d - a)
                .sum();
            standing += stand;
            // Waiting that certainly happened: standing time beyond the maximum
            // processing the visits could have consumed.
            let certain_wait = (stand - max_proc * visits as f64).max(0.0);
            unrecorded += (certain_wait - dot.idle_time).max(0.0);
        }
    }

    println!("standing {standing:.0} min, provably-unrecorded idle {unrecorded:.0} min");
    println!("exec_eff reported {:.2}%", r.execution_efficiency);
    assert_eq!(
        unrecorded, 0.0,
        "{unrecorded:.0} min of waiting is in the denominator but not in idle_time, \
         so exec_eff overstates efficiency"
    );
}
