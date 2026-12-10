//! `execution_efficiency` must respond to transport time.
//!
//! It is documented as experiment-centric `processing / (processing + wait)`, and
//! from an experiment's point of view a dot riding between benches is not doing
//! useful work — so transport belongs in `wait`. It once did not: `overhead_pct`
//! divided by standing time alone (`Σ departure - arrival` over node visits),
//! and transport is the gap BETWEEN a departure and the next arrival, so it
//! entered neither term. The metric read ~99% at every transport magnitude.
//!
//! Two defects produced that, both fixed and both pinned here:
//!   1. `visit_passive` waited on a busy node but the wait was never added to
//!      `idle_time`, so queueing counted as work (see `tests/idleaudit.rs`).
//!   2. The denominator excluded transit entirely.
//!
//! Sweeps hop cost over four decades with processing fixed, and prints:
//!   - `exec_eff`  the reported metric
//!   - `elapsed`   realized experiment lifetime (arrival to last departure)
//!   - `moving`    realized transport minutes (departure[i] -> arrival[i+1])
//!   - `proc`      realized processing, which must NOT move with transport
//!   - `honest`    processing / elapsed, computed here as an independent check

use simlab::parameters::Parameters;
use simlab::{demand, engine, graph, scheduler};

/// Transport multipliers: instant, default, and up to 1000x the default hop.
const HOP_SCALES: [f64; 7] = [0.0, 0.1, 1.0, 10.0, 50.0, 200.0, 1000.0];

fn params_at(hop_scale: f64) -> Parameters {
    Parameters {
        // 100 instruments, not 36: transport must be the ONLY thing degrading the
        // metric, so the facility has to be uncongested at hop 0. At 36 the
        // instant-transport case already scores 31% on queueing alone, which would
        // let a transport regression hide inside contention.
        bpa_num: 10,
        ipb_num: 10,
        total_experiments: 200,
        samples_min: 2,
        samples_max: 3,
        steps_min: 2,
        steps_max: 3,
        dist_balance: 0.5,
        // Processing left at the defaults; only the hops move.
        b2b_time: 2.0 * hop_scale,
        i2i_time: 0.5 * hop_scale,
        ..Parameters::default()
    }
}

/// Realized minutes, split into standing-at-a-node and moving-between-nodes.
/// Both are read off the recorded arrival/departure stamps, so neither depends
/// on a configured knob.
fn realized(dots: &[simlab::paths::DotPath]) -> (f64, f64, f64) {
    let mut standing = 0.0;
    let mut moving = 0.0;
    let mut idle = 0.0;
    for d in dots {
        idle += (0..d.arrivals.len()).filter(|&i| !parked(d, i)).map(|i| d.idles[i]).sum::<f64>();
        for i in 0..d.arrivals.len() {
            if !parked(d, i) {
                standing += d.departures[i] - d.arrivals[i];
            }
            if i + 1 < d.arrivals.len() {
                moving += (d.arrivals[i + 1] - d.departures[i]).max(0.0);
            }
        }
    }
    (standing, moving, idle)
}

/// Visit `i` is a Q3 storage pass (rebuild slice 5b): a visit to the plate's own storage node
/// between two others. It is real storage-robot time, but it happens only when consecutive steps
/// meet at one instrument with others waiting there, which transport changes; so it is the
/// schedule's, not the configured processing this file holds fixed, and is left out of `proc`
/// (its standing time and its wait both); the legs to and from it stay in `moving`.
fn parked(d: &simlab::paths::DotPath, i: usize) -> bool {
    i > 0 && i + 1 < d.arrivals.len() && d.steps[i] == d.steps[0]
}

fn row(hop_scale: f64) -> (f64, f64, f64, f64) {
    let p = params_at(hop_scale);
    let g = graph::Graph::build(&p);
    let ev = demand::generate(&p, 7);
    let s = scheduler::from_name(&p.scheduler_type);
    let r = engine::run(&g, &p, &ev, 7, &*s);

    let n = r.experiments.len().max(1) as f64;
    let mut standing = 0.0;
    let mut moving = 0.0;
    let mut idle = 0.0;
    let mut elapsed = 0.0;
    for e in &r.experiments {
        let (s2, m, i) = realized(&e.path.dots);
        let dots = e.path.dots.len().max(1) as f64;
        standing += s2 / dots;
        moving += m / dots;
        idle += i / dots;
        elapsed += e.path.total_time;
    }
    let proc = (standing - idle).max(0.0);
    // Experiment-centric: useful work over the whole lifetime, transport included.
    let honest = if elapsed > 0.0 { proc / elapsed * 100.0 } else { 0.0 };
    println!(
        "{:>7.1} {:>9.2} {:>10.1} {:>10.1} {:>10.1} {:>9.2}",
        hop_scale,
        r.execution_efficiency,
        elapsed / n,
        moving / n,
        proc / n,
        honest
    );
    (r.execution_efficiency, moving / n, honest, proc / n)
}

#[test]
fn execution_efficiency_versus_transport() {
    println!("\n=== exec_eff vs transport magnitude (processing fixed) ===");
    println!(
        "{:>7} {:>9} {:>10} {:>10} {:>10} {:>9}",
        "hopx", "exec_eff", "elapsed", "moving", "proc", "honest"
    );
    let rows: Vec<(f64, f64, f64, f64)> = HOP_SCALES.iter().map(|&h| row(h)).collect();

    let (eff0, mov0, hon0, _) = rows[0];
    let (eff1, mov1, hon1, _) = rows[rows.len() - 1];
    println!("\ntransport {mov0:.1} -> {mov1:.1} min/exp ({:.0}x)", mov1 / mov0.max(1e-9));
    println!("  exec_eff {eff0:.2} -> {eff1:.2}  (swing {:+.2} points)", eff1 - eff0);
    println!("  honest   {hon0:.2} -> {hon1:.2}  (swing {:+.2} points)", hon1 - hon0);

    // The regression this file exists for: transport must move the metric. The
    // pre-fix implementation scored 79.47 -> 16.03 only through induced node
    // contention; with transit inside the denominator the collapse is total.
    assert!(eff0 > 60.0, "instant transport should score well, got {eff0:.2}");
    assert!(eff1 < 5.0, "transport-dominated should collapse, got {eff1:.2}");

    // Monotone non-increasing in hop cost: more moving can never look better.
    for w in rows.windows(2) {
        assert!(
            w[1].0 <= w[0].0 + 1.0,
            "exec_eff rose with transport: {:.2} -> {:.2}",
            w[0].0,
            w[1].0
        );
    }

    // Processing is configured identically in every row, so realized processing
    // must not move. It used to drift 87.6 -> 560.1, because unrecorded passive
    // waiting was being counted as work (`standing - idle` with idle missing).
    let procs: Vec<f64> = rows.iter().map(|r| r.3).collect();
    let (lo, hi) = procs.iter().fold((f64::MAX, 0.0f64), |(l, h), &p| (l.min(p), h.max(p)));
    assert!(
        hi - lo < 1.0,
        "realized processing drifted with transport: {lo:.1} .. {hi:.1}"
    );
}
