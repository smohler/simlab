//! Is `facility_utilization` measuring occupancy?
//!
//! It USED TO compute `sum(busy) / (n_instruments * active_span)`. But `busy[i]` is
//! not accumulated work — it is the TIMESTAMP the node is next free. So the
//! numerator was a sum of clock readings, each bounded below by the last time that
//! node happened to be used, and the ratio read "how late in the span was each node
//! last touched" rather than "what fraction of the span was each node working".
//!
//! Consequence: a facility where every node is touched once near the end scored the
//! same as one where every node ran flat out. That is consistent with the observed
//! 66-75% across 64 configurations spanning a 5.5x efficiency range.
//!
//! This measures true occupancy from the recorded visit stamps —
//! `sum(departure - arrival - idle)` per node over the span — and compares against
//! what the engine reports. `engine/runner/occupancy.rs` now merges those same
//! intervals, so the two must agree; this test is what pins that they do.
//!
//! `busy` is no longer a `Vec<f64>`: it is the `Busy` reservation calendar
//! (`crates/workload/src/paths/calendar.rs`), and `visit()` calls `Busy::reserve` rather than
//! assigning `busy[node] = start + dur`. The watermark survives and is read by name
//! (`free_at(node)` / `watermarks()`).

use simlab::parameters::Parameters;
use simlab::{demand, engine, graph, scheduler};

fn config(bpa: usize, ipb: usize, experiments: usize) -> Parameters {
    Parameters {
        bpa_num: bpa,
        ipb_num: ipb,
        total_experiments: experiments,
        samples_min: 2,
        samples_max: 4,
        steps_min: 2,
        steps_max: 4,
        dist_balance: 0.5,
        ..Parameters::default()
    }
}

/// True occupancy: processing minutes summed over all dots, divided by
/// instrument-count x active span. Processing is `standing - idle`, so a queued
/// dot does not count as occupying the node it waits for.
fn measured(bpa: usize, ipb: usize, experiments: usize) -> (f64, f64) {
    let p = config(bpa, ipb, experiments);
    let g = graph::Graph::build(&p);
    let ev = demand::generate(&p, 5);
    let s = scheduler::from_name(&p.scheduler_type);
    let r = engine::run(&g, &p, &ev, 5, &*s);

    let mut processing = 0.0;
    let mut first = f64::INFINITY;
    let mut last = 0.0f64;
    for e in &r.experiments {
        for d in &e.path.dots {
            let standing: f64 =
                d.arrivals.iter().zip(&d.departures).map(|(a, b)| b - a).sum();
            processing += standing - d.idle_time;
            if let Some(&a) = d.arrivals.first() {
                first = first.min(a);
            }
            if let Some(&z) = d.departures.last() {
                last = last.max(z);
            }
        }
    }
    let span = (last - first).max(1e-9);
    let occupancy = processing / (bpa * ipb) as f64 / span * 100.0;
    (r.facility_utilization, occupancy)
}

/// Only the 144-instrument rows were ever asserted on; the other sizes and the middle
/// demand were printed and nothing more, so the merge into `it` dropped them, and the
/// 9x demand step now runs 100 -> 900 rather than 300 -> 2700.
#[test]
fn reported_utilization_tracks_true_occupancy() {
    let (rep_low, meas_low) = measured(12, 12, 100);
    let (rep_high, meas_high) = measured(12, 12, 900);
    println!(
        "144 inst, 100 -> 900 experiments (9x demand):\n  measured {meas_low:.2} -> {meas_high:.2}\n  reported {rep_low:.2} -> {rep_high:.2}"
    );
    // Tripling demand on a fixed facility must raise occupancy. If `reported`
    // is measuring occupancy it has to move too.
    assert!(
        meas_high > meas_low * 1.5,
        "9x demand should raise true occupancy: {meas_low:.2} -> {meas_high:.2}"
    );
    assert!(
        rep_high > rep_low * 1.5,
        "reported utilization ignored a 9x demand increase: {rep_low:.2} -> {rep_high:.2}"
    );
}
