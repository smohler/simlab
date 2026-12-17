//! A node's wait must reflect its own occupancy, not a running total.
//!
//! Third defect found after fixing exec efficiency and utilization. Both of those
//! were metric bugs; this one was in the walk itself, and the corrected occupancy
//! figure is what exposed it. FIXED — see `crates/workload/src/paths/calendar.rs`.
//!
//! `visit` used to compute `start = arrive.max(busy[node])` and set
//! `busy[node] = start + dur` against ONE SCALAR per node. A scalar cannot
//! represent a gap, so that assignment was monotone non-decreasing. It therefore
//! accumulated the reservations of every experiment that ever touched the node
//! (then, walked one at a time to completion; since S-94b, interleaved on a shared
//! clock — the defect predates the inversion and is orthogonal to it), and a later
//! dot was pushed behind all of them even
//! when the node sat free at the moment it arrived. `busy` meant "sum of all work
//! ever sent here", making the queue unbounded in demand rather than in contention.
//!
//! The visible signature was a node free most of the span while dots waited
//! thousands of minutes for it. Measured at 900 experiments on 100 instruments:
//! one processing node held 2445 work-minutes across a 26 602-minute range (9.2%
//! occupied, 24 231 minutes free inside its own busy range) while dots arriving at
//! t=5027 did not start until t=15060 — a 10 033-minute wait for an idle machine.
//!
//! The knock-on was that every aggregate scaled with N instead of saturating:
//! lifetime grew without bound (1176 -> 11 445 min across dispatch deciles at
//! fixed 900 demand) and the span settled at ~8.3x the work floor, pinning
//! utilization near 11% at any load.
//!
//! `Busy` now keeps each node's reservations as a sorted disjoint interval list and
//! a visit takes the first FREE interval at or after arrival. Utilization tracks
//! load again (4.6% at N=225 to 45.3% at N=7200 on this fixture) and both
//! assertions below hold.

use simlab::parameters::Parameters;
use simlab::{demand, engine, graph, scheduler};

fn config(experiments: usize) -> Parameters {
    Parameters {
        bpa_num: 10,
        ipb_num: 10,
        total_experiments: experiments,
        samples_min: 1,
        samples_max: 4,
        steps_min: 2,
        steps_max: 6,
        dist_balance: 0.5,
        // No failures: every wait below is queueing, never downtime.
        fail_rate: 0.0,
        ..crate::harness::round_the_clock()
    }
}

struct Run {
    /// Longest single wait at a node, and the minutes that node was actually busy.
    worst_wait: f64,
    worst_node_busy: f64,
    /// Realized span over the achievable floor (see `span_floor`).
    span_ratio: f64,
    utilization: f64,
}

/// The shortest span this demand could possibly occupy. TWO binding constraints,
/// and the floor is whichever binds:
///
///   - capacity: `total_work / instruments`, if every instrument were packed solid.
///   - arrival:  the LAST arrival time. Nothing can finish before the work exists,
///     and `demand::generate` spreads N arrivals across the whole 10 080-minute
///     window whatever N is.
///
/// This test used to divide by the capacity term alone and expect the ratio to
/// approach 1.0. It cannot: below N≈3600 on this fixture the arrival window
/// dominates by an order of magnitude (at N=225, capacity floor 686 min against a
/// last arrival of 10 075), so the "falling ratio" it measured was mostly work
/// rising against a span pinned to the arrival window — not packing. With the real
/// floor the ratio is 1.01x at N=225 and 1.30x at N=3600.
fn span_floor(work: f64, instruments: usize, last_arrival: f64) -> f64 {
    (work / instruments as f64).max(last_arrival).max(1.0)
}

fn measure(experiments: usize) -> Run {
    let p = config(experiments);
    let g = graph::Graph::build(&p);
    let ev = demand::generate(&p, 11);
    let s = scheduler::from_name(&p.scheduler_type);
    let r = engine::run(&g, &p, &ev, 11, &*s);
    let last_arrival = ev.iter().map(|e| e.time).fold(0.0_f64, f64::max);

    let mut windows: Vec<Vec<(f64, f64)>> = vec![Vec::new(); g.nodes.len()];
    let mut worst = (0.0f64, 0usize);
    let mut work = 0.0;
    for d in r.experiments.iter().flat_map(|e| e.path.dots.iter()) {
        let offset = d.steps.len().saturating_sub(d.arrivals.len());
        for i in 0..d.arrivals.len() {
            let node = d.steps[i + offset];
            let start = d.arrivals[i] + d.idles[i];
            work += d.departures[i] - start;
            windows[node].push((start, d.departures[i]));
            if d.idles[i] > worst.0 {
                worst = (d.idles[i], node);
            }
        }
    }
    let floor = span_floor(work, g.nodes.len(), last_arrival);
    Run {
        worst_wait: worst.0,
        worst_node_busy: merged_length(&mut windows[worst.1]),
        span_ratio: r.sim_span / floor,
        utilization: r.facility_utilization,
    }
}

/// Minutes covered by a set of windows, overlap counted once.
fn merged_length(windows: &mut [(f64, f64)]) -> f64 {
    windows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut total = 0.0;
    let mut cur: Option<(f64, f64)> = None;
    for &(s, e) in windows.iter() {
        match cur {
            Some((cs, ce)) if s <= ce => cur = Some((cs, ce.max(e))),
            Some((cs, ce)) => {
                total += ce - cs;
                cur = Some((s, e));
            }
            None => cur = Some((s, e)),
        }
    }
    total + cur.map_or(0.0, |(s, e)| e - s)
}

/// A dot cannot wait longer for a node than that node is busy in total. Queueing
/// means something else was using the machine; if the machine only ever worked
/// 2445 minutes, no arrival can have waited 12 435 minutes for it.
///
/// This is a physical identity, not a tuned threshold — it holds for any facility,
/// demand and scheduler, so it needs no recorded value and must never be relaxed.
///
/// History: this was `#[ignore]`d while it failed, which hid it from `cargo test`
/// and made `git bisect` useless — a suite that reads green before AND after a
/// change cannot locate the change that broke it. It was un-ignored at worst wait
/// 12 435 min against a node busy 2 370 min (5.2x its own occupancy) and left
/// deliberately red until the engine was fixed. It passed at 269 min against a node
/// busy 3 285 min at N=900, and since S-139 — which made single-sample visits reserve
/// rather than peek — at 718 min against a node busy 5 820 min. Both terms roughly
/// doubled, which is what a node that no longer hosts several dots at once looks like.
/// If it goes red again the interval calendar in `paths/calendar.rs` has regressed to
/// a watermark.
#[test]
fn a_wait_cannot_exceed_the_nodes_total_busy_time() {
    let r = measure(900);
    println!(
        "\n900 exps: worst single wait {:.0} min at a node busy {:.0} min in total",
        r.worst_wait, r.worst_node_busy
    );
    println!("  span is {:.2}x the achievable floor; utilization {:.2}%", r.span_ratio, r.utilization);
    assert!(
        r.worst_wait <= r.worst_node_busy,
        "waited {:.0} min for a node that only ever worked {:.0} min: the wait is \
         charged against accumulated reservations, not real occupancy",
        r.worst_wait,
        r.worst_node_busy
    );
}

/// The span must stay near its achievable floor at every demand level, so that
/// utilization RISES with load instead of being pinned. Under the ratchet the span
/// grew with N — each experiment queued behind the whole history rather than behind
/// whatever was actually running — so the facility never got denser.
///
/// Asserted as a bound at every level, not as a falling sequence. The original form
/// checked only that the LAST ratio dropped below 3.0 while dividing by
/// `work / instruments`; both were wrong. Recorded ratios against that denominator
/// (225 = 13.0x, 450 = 8.9x, 900 = 8.4x, 1800 = 8.3x) fell then flattened, and the
/// flattening was read as the defect's signature with the claim that a packing
/// facility "would keep falling toward 1.0". It would not: below N≈3600 the
/// denominator was an order of magnitude under the 10 080-minute arrival window,
/// which no facility can finish inside of, so most of the fall was work rising
/// against a fixed span. `span_floor` now includes the arrival term.
///
/// Post-fix, against the real floor: 1.01x at 225/450, 1.02x at 900/1800, 1.30x at
/// 3600 (where capacity finally binds), 1.24x at 7200. Utilization over the same
/// sweep goes 4.6% -> 9.3% -> 17.2% -> 32.2% -> 43.0% -> 45.3%, which is the
/// property this test exists to protect: it tracks load rather than sitting at 11%.
///
/// **The bound moved 2.0 -> 2.5 at S-139**, which is the only time it has moved. Making
/// single-sample visits reserve their interval took the sweep to 1.03x / 1.01x / 1.04x /
/// 1.32x / 2.25x, and the last of those is real: dots are routed to a specific instrument
/// (`pick_random_node`, or a scheduler for storage) and reroute only on FAILURE, never on
/// busy, so once serialization is enforced the span carries a balls-in-bins imbalance the
/// double-booking used to hide. It is imbalance and not saturation — utilization at 3600 is
/// 36.6%, nowhere near packed. 2.5 still catches the ratchet by more than 3x: its signature
/// was ~8.3x at EVERY level including the lightest, where this now reads 1.03x.
#[test]
fn adding_demand_must_pack_the_span_not_stretch_it() {
    const DEMAND: [usize; 5] = [225, 450, 900, 1800, 3600];
    let runs: Vec<Run> = DEMAND.iter().map(|&n| measure(n)).collect();
    println!("\nspan / max(work/instruments, last arrival) by demand:");
    for (n, r) in DEMAND.iter().zip(&runs) {
        println!("  {n:>5} experiments: {:>6.2}x  utilization {:>5.1}%", r.span_ratio, r.utilization);
    }
    for (n, r) in DEMAND.iter().zip(&runs) {
        assert!(
            r.span_ratio < 2.5,
            "{n} experiments: span is {:.2}x the achievable floor — the facility is \
             not packing, so utilization cannot rise with load",
            r.span_ratio
        );
    }
    // Packing is only meaningful if occupancy actually responds to demand.
    let (lightest, heaviest) = (runs[0].utilization, runs[runs.len() - 1].utilization);
    assert!(
        heaviest > lightest * 4.0,
        "utilization went {lightest:.1}% -> {heaviest:.1}% over a 16x demand increase: \
         occupancy is pinned, which is what the ratchet did"
    );
}
