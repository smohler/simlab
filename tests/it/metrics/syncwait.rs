//! Is sibling-wait real, and does it trade off against backlog?
//!
//! THE BLIND SPOT. `converge` (`paths/builder/declared/stage.rs`; `converge_multi` in the drawn
//! walk's `group.rs` until rebuild slice 4 deleted it) stamps EVERY dot in
//! a multi-sample group with the same arrival `t = max(sibling departure + hop)`,
//! computed by `compute_sync_time`. So a dot that reached the handler early is
//! recorded as having arrived when the LAST sibling did: its wait for the group is
//! never pushed to `idles` and never added to `idle_time`. The facility's most
//! characteristic wait — a multi-plate instrument holding early samples until the
//! group is complete — is currently invisible to every metric.
//!
//! It is recoverable from the stamps without changing the walk: a dot's own earliest
//! possible arrival at visit `i` is `departures[i-1] + edge_weight(steps[i-1],
//! steps[i])`, and the gap between that and the recorded `arrivals[i]` is time the
//! dot spent waiting for siblings rather than for a busy machine.
//!
//! THE HYPOTHESIS UNDER TEST (user's): sibling-wait and backlog are two ends of one
//! trade-off. Dispatching eagerly regardless of readiness keeps backlog low but
//! makes groups assemble badly, so sibling-wait is high. A scheduler that held work
//! back until the instruments were ready would cut sibling-wait and raise backlog.
//! `storage_capacity` is the closest available proxy for "hold work back", since the
//! slot is held to finish and a tight buffer defers dispatch.

use simlab::graph::{Graph, NodeCapacity};
use simlab::parameters::Parameters;
use simlab::{demand, engine, graph, paths, scheduler};

const SEED: u64 = 17;

pub struct Row {
    /// Recorded per-visit wait: queueing for a BUSY node.
    pub idle: f64,
    /// Reconstructed: waiting for SIBLINGS at a converge point. Invisible today.
    pub sync: f64,
    /// Sync wait as a share of all waiting a dot does.
    pub sync_share: f64,
}

/// A dot's earliest possible arrival at visit `i`, ignoring group synchronization:
/// it departs the previous node and rides one hop. Anything later than this is
/// waiting imposed by something other than the dot's own progress.
fn sibling_wait(dot: &paths::DotPath, g: &Graph, offset: usize) -> f64 {
    let mut total = 0.0;
    for i in 1..dot.arrivals.len() {
        let (prev, cur) = (dot.steps[i - 1 + offset], dot.steps[i + offset]);
        if g.nodes[cur].traits.capacity != NodeCapacity::MultiSample {
            continue;
        }
        let earliest = dot.departures[i - 1] + g.edge_weight(prev, cur);
        total += (dot.arrivals[i] - earliest).max(0.0);
    }
    total
}

pub fn measure(p: &Parameters) -> Row {
    let g = graph::Graph::build(p);
    let ev = demand::generate(p, SEED);
    let s = scheduler::from_name(&p.scheduler_type);
    let r = engine::run(&g, p, &ev, SEED, &*s);

    let mut sync = 0.0;
    let mut n = 0usize;
    for d in r.experiments.iter().flat_map(|e| e.path.dots.iter()) {
        let offset = d.steps.len().saturating_sub(d.arrivals.len());
        sync += sibling_wait(d, &g, offset);
        n += 1;
    }
    let sync = if n > 0 { sync / n as f64 } else { 0.0 };
    let idle = r.avg_idle_time;
    let total_wait = sync + idle + r.avg_backlog_time;
    Row {
        idle,
        sync,
        sync_share: if total_wait > 0.0 { sync / total_wait * 100.0 } else { 0.0 },
    }
}

pub fn params(cap: usize, samples_max: usize) -> Parameters {
    Parameters {
        bpa_num: 6,
        ipb_num: 6,
        total_experiments: 200,
        samples_min: 1,
        samples_max,
        steps_min: 2,
        steps_max: 6,
        dist_balance: 0.5,
        storage_capacity: cap,
        ..Parameters::default()
    }
}

/// The blind spot itself: sibling-wait exists and is NOT counted in `idle_time`.
/// If this ever reports ~0, `converge` started stamping real arrivals and the
/// reconstruction above is no longer needed.
#[test]
fn sibling_wait_exists_and_is_uncounted() {
    let r = measure(&params(20, 4));
    println!(
        "sync {:.1} min/dot vs recorded idle {:.1} — sync is {:.1}% of all waiting",
        r.sync, r.idle, r.sync_share
    );
    assert!(
        r.sync > 1.0,
        "expected measurable sibling-wait at samples_max=4, got {:.3}",
        r.sync
    );
}
