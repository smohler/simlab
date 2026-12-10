//! Demand must move utilization (docs/ARCHITECTURE.md, Key metrics): the old numerator summed the
//! TIMESTAMP each node is next free, which "saturated at 60-90% regardless of demand".
//!
//! Trimmed in the merge into `it`. This file was the parameter-lever survey (transit
//! fraction, workload depth, demand, plus an ignored report). Transit is pinned by
//! `metrics::transitblind` and workload width by `demand::complexityrange`; the depth
//! findings named no invariant. What is left is the one lever docs/ARCHITECTURE.md names.
//!
//! Run at 36 instruments (6x6), where the facility contends and a lever has
//! something to act on.

use simlab::parameters::Parameters;
use simlab::{demand, engine, graph, scheduler};

const SEED: u64 = 17;

fn base(total_experiments: usize) -> Parameters {
    Parameters {
        bpa_num: 6,
        ipb_num: 6,
        total_experiments,
        samples_min: 1,
        samples_max: 4,
        steps_min: 2,
        steps_max: 6,
        dist_balance: 0.5,
        ..Parameters::default()
    }
}

fn utilization(p: &Parameters) -> f64 {
    let g = graph::Graph::build(p);
    let ev = demand::generate(p, SEED);
    let s = scheduler::from_name(&p.scheduler_type);
    engine::run(&g, p, &ev, SEED, &*s).facility_utilization
}

/// DEMAND moves utilization, monotonically, across a 16x range.
///
/// This test once carried a KNOWN DEFECT `#[ignore]` and the opposite conclusion —
/// flat at ~14-15%, "the span grows in proportion instead of the facility packing".
/// That was the watermark: `busy[node]` was a monotone non-decreasing timestamp, so
/// every arrival was pushed behind the entire history and the span absorbed any load.
/// The interval calendar in `crates/workload/src/paths/calendar.rs` fills gaps instead, so demand
/// lands where the facility has room and occupancy tracks it. The `> 50.0` threshold
/// is the ORIGINAL, unchanged.
#[test]
fn demand_must_move_utilization() {
    let u: Vec<f64> = [50, 200, 800].iter().map(|&n| utilization(&base(n))).collect();
    let (lo, hi) = (u[0].min(u[2]), u[0].max(u[2]));
    let spread = (hi - lo) / lo * 100.0;
    assert!(
        spread > 50.0,
        "default rule: 16x more work moved utilization only {spread:.1}%: span-bound, not load-driven"
    );
    assert!(
        u[0] < u[1] && u[1] < u[2],
        "default rule: utilization must RISE with demand, not merely vary: {u:?}"
    );
}
