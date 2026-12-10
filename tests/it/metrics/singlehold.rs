//! Does a `SingleSample` instrument ever hold two dots at once?
//!
//! It is defined not to: one dot at a time is what `SingleSample` MEANS, and
//! `facility_utilization` relies on it — `occupancy.rs` merges each node's intervals so a
//! `MultiSample` node hosting n dots is busy once rather than n times, which silently absorbs
//! a double-booking on a single-sample node into the same merge.
//!
//! The census below is the instrument: it reconstructs `[arrivals[i] + idles[i],
//! departures[i])` per node exactly as `occupancy::push_dot_spans` does, then counts
//! overlapping pairs on single-sample nodes and the worst concurrency reached.

use simlab::graph::{NodeCapacity, NodeTraits};
use simlab::parameters::Parameters;
use simlab::{demand, engine, graph, scheduler};

/// The size S-139 measured at: enough dots per experiment that one diverge outruns the
/// incubators on a bench, small enough to sweep by hand.
fn config() -> Parameters {
    Parameters {
        bpa_num: 6,
        ipb_num: 6,
        total_experiments: 120,
        samples_min: 2,
        samples_max: 4,
        steps_min: 2,
        steps_max: 4,
        dist_balance: 0.5,
        ..Parameters::default()
    }
}

/// One dot's hold on one node: when it started occupying, when it left, whose it was.
#[derive(Clone, Copy, Debug)]
struct Hold {
    start: f64,
    end: f64,
    experiment: usize,
}

/// What a sweep of one node's holds found.
#[derive(Default, Debug)]
struct Census {
    /// Overlapping pairs, split by whether the two dots share an experiment.
    same: usize,
    cross: usize,
    /// Most dots holding one node at the same instant.
    peak: usize,
    /// Nodes that were used at all.
    used: usize,
    /// Holds on single-sample nodes. Unchanged by S-139, which rebooked the work rather
    /// than removing any of it — so it is the control on the pair count.
    total: usize,
}

fn single_sample(traits: NodeTraits) -> bool {
    traits.capacity == NodeCapacity::SingleSample
}

/// Per node, every interval a dot occupied it for — the same reconstruction
/// `occupancy::push_dot_spans` does, tagged with the experiment so the census can tell an
/// intra-experiment diverge from two experiments colliding.
fn collect_holds(experiments: &[engine::Outcome], nodes: usize) -> Vec<Vec<Hold>> {
    let mut holds = vec![Vec::new(); nodes];
    for dot in experiments.iter().flat_map(|e| e.path.dots.iter()) {
        let offset = dot.steps.len().saturating_sub(dot.arrivals.len());
        for i in 0..dot.arrivals.len() {
            let Some(&node) = dot.steps.get(i + offset) else { continue };
            let start = dot.arrivals[i] + dot.idles.get(i).copied().unwrap_or(0.0);
            if dot.departures[i] > start && node < nodes {
                holds[node].push(Hold { start, end: dot.departures[i], experiment: dot.experiment_id });
            }
        }
    }
    holds
}

/// Half-open `[start, end)`, so a hand-off at one instant is not an overlap.
fn overlaps(a: &Hold, b: &Hold) -> bool {
    a.start < b.end && b.start < a.end
}

/// Overlapping pairs on one node, by direct comparison rather than a sweep: at these counts
/// the quadratic is free, and it is the definition rather than a reconstruction of it.
fn count_pairs(holds: &[Hold], census: &mut Census) {
    for (i, a) in holds.iter().enumerate() {
        for b in holds[i + 1..].iter().filter(|b| overlaps(a, b)) {
            census.same += usize::from(a.experiment == b.experiment);
            census.cross += usize::from(a.experiment != b.experiment);
        }
    }
    census.total += holds.len();
}

/// Peak concurrency on one node: +1 at each start, -1 at each end, ends first at a tie so a
/// hand-off at an instant is not counted as an overlap.
fn peak_concurrency(holds: &[Hold]) -> usize {
    let mut events: Vec<(f64, i32)> = Vec::with_capacity(holds.len() * 2);
    for h in holds {
        events.push((h.start, 1));
        events.push((h.end, -1));
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let (mut cur, mut peak) = (0i32, 0i32);
    for (_, delta) in events {
        cur += delta;
        peak = peak.max(cur);
    }
    peak as usize
}

fn run_at(params: &Parameters) -> (graph::Graph, engine::Results) {
    let g = graph::Graph::build(params);
    let ev = demand::generate(params, 5);
    let s = scheduler::from_name(&params.scheduler_type);
    let r = engine::run(&g, params, &ev, 5, &*s);
    (g, r)
}

fn census(params: &Parameters) -> Census {
    let (g, r) = run_at(params);
    let mut out = Census::default();
    for (node, holds) in collect_holds(&r.experiments, g.nodes.len()).iter().enumerate() {
        if holds.is_empty() || !single_sample(g.nodes[node].traits) {
            continue;
        }
        out.used += 1;
        count_pairs(holds, &mut out);
        out.peak = out.peak.max(peak_concurrency(holds));
    }
    out
}

/// The invariant: a single-sample instrument hosts one dot at a time, so the overlap
/// count over a whole run is zero.
#[test]
fn no_single_sample_node_holds_two_dots_at_once() {
    // Measured at HEAD before the fix: 591 overlapping pairs (396 same-experiment, 195
    // cross) over 1470 holds on 15 nodes, peak 7 concurrent. S-139's own text says 378
    // pairs — a stale figure, under no counting rule I could reproduce. `total` is the
    // control: the fix rebooked the work rather than removing any, so it stays 1470.
    let seen = census(&config());
    println!(
        "\n=== single-sample holds, 6x6/120, seed 5 ===\n\
         nodes used {}  holds {}  overlapping pairs {} (same-experiment {}, cross {})  \
         peak concurrency {}",
        seen.used, seen.total, seen.same + seen.cross, seen.same, seen.cross, seen.peak
    );
    assert_eq!(
        (seen.same, seen.cross), (0, 0),
        "a single-sample instrument hosted two dots at once over {} nodes, peak {}",
        seen.used, seen.peak
    );
    assert!(seen.peak <= 1, "peak concurrency {} on a single-sample node", seen.peak);
}
