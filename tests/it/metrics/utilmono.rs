//! The invariant that defines utilization: at FIXED demand, buying more
//! instruments must lower it. Idle iron cannot raise occupancy.
//!
//! `facility_utilization` USED TO compute `sum(busy) / (n * active_span)`, but
//! `busy[i]` is the TIMESTAMP a node is next free, not accumulated work. Summing
//! timestamps means a node touched once late in the week contributes nearly the
//! whole span, so the ratio was closer to "how late was each node last used" than
//! to occupancy — and adding instruments barely moved it. That is the defect this
//! test was written against; it is fixed in `engine/runner/occupancy.rs`, which
//! merges the recorded visit intervals instead.
//!
//! `busy` is no longer a `Vec<f64>` either: it is the `Busy` reservation calendar
//! (`crates/workload/src/paths/calendar.rs`), and `visit()` calls `Busy::reserve`. The
//! watermark survives and is read by name (`free_at(node)` / `watermarks()`).
//!
//! Sweeps instrument count over an order of magnitude at fixed demand, median of
//! several seeds, and asserts monotone decrease.

use simlab::parameters::Parameters;
use simlab::{demand, engine, graph, scheduler};

/// Fixed demand; only the facility grows.
const EXPERIMENTS: usize = 200;
const SEEDS: [u64; 3] = [3, 17, 31];
/// 16 -> 400 instruments, a 25x capacity range at constant demand.
const SIZES: [(usize, usize); 6] = [(4, 4), (5, 5), (6, 6), (10, 10), (14, 14), (20, 20)];

fn config(bpa: usize, ipb: usize) -> Parameters {
    Parameters {
        bpa_num: bpa,
        ipb_num: ipb,
        total_experiments: EXPERIMENTS,
        samples_min: 2,
        samples_max: 4,
        steps_min: 2,
        steps_max: 4,
        dist_balance: 0.5,
        trash_probability: 0.0, // the 4x4 layout holds no trash
        ..Parameters::default()
    }
}

/// (reported, measured) occupancy. Measured sums real processing minutes
/// (`standing - idle`, so a queued dot does not count as occupying) over
/// instrument-count x active span.
fn one(bpa: usize, ipb: usize, seed: u64) -> (f64, f64) {
    let p = config(bpa, ipb);
    let g = graph::Graph::build(&p);
    let ev = demand::generate(&p, seed);
    let s = scheduler::from_name(&p.scheduler_type);
    let r = engine::run(&g, &p, &ev, seed, &*s);

    let mut processing = 0.0;
    let mut first = f64::INFINITY;
    let mut last = 0.0f64;
    for e in &r.experiments {
        for d in &e.path.dots {
            let standing: f64 = d.arrivals.iter().zip(&d.departures).map(|(a, b)| b - a).sum();
            processing += standing - d.idle_time;
            first = first.min(*d.arrivals.first().unwrap_or(&f64::INFINITY));
            last = last.max(*d.departures.last().unwrap_or(&0.0));
        }
    }
    let span = (last - first).max(1e-9);
    (r.facility_utilization, processing / (bpa * ipb) as f64 / span * 100.0)
}

fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    xs[xs.len() / 2]
}

#[test]
fn more_instruments_at_fixed_demand_must_lower_utilization() {
    println!("\n=== {EXPERIMENTS} experiments fixed, facility grows 16 -> 400 ===");
    println!("{:>6} {:>10} {:>10}", "inst", "reported", "measured");
    let mut rows = Vec::new();
    for (bpa, ipb) in SIZES {
        let runs: Vec<(f64, f64)> = SEEDS.iter().map(|&s| one(bpa, ipb, s)).collect();
        let rep = median(runs.iter().map(|r| r.0).collect());
        let meas = median(runs.iter().map(|r| r.1).collect());
        println!("{:>6} {rep:>10.2} {meas:>10.2}", bpa * ipb);
        rows.push((bpa * ipb, rep, meas));
    }

    // Report every violation before asserting, so the failure names all of them.
    let mut bad_rep = Vec::new();
    let mut bad_meas = Vec::new();
    for w in rows.windows(2) {
        if w[1].1 > w[0].1 {
            bad_rep.push(format!("{} -> {}: {:.2} -> {:.2}", w[0].0, w[1].0, w[0].1, w[1].1));
        }
        if w[1].2 > w[0].2 {
            bad_meas.push(format!("{} -> {}: {:.2} -> {:.2}", w[0].0, w[1].0, w[0].2, w[1].2));
        }
    }
    println!("\nreported rises: {bad_rep:?}");
    println!("measured rises: {bad_meas:?}");
    println!(
        "16 -> 400 inst (25x capacity): reported {:.2} -> {:.2} ({:.2}x), measured {:.2} -> {:.2} ({:.2}x)",
        rows[0].1,
        rows[rows.len() - 1].1,
        rows[0].1 / rows[rows.len() - 1].1,
        rows[0].2,
        rows[rows.len() - 1].2,
        rows[0].2 / rows[rows.len() - 1].2.max(1e-9),
    );

    assert!(bad_meas.is_empty(), "true occupancy rose with capacity: {bad_meas:?}");
    assert!(bad_rep.is_empty(), "reported utilization rose with capacity: {bad_rep:?}");
}
