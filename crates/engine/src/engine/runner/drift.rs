//! Calendar prediction error (S-75): what the walk's `Busy` calendar says a node is
//! free at, against when the recorded events say it actually was.
//!
//! Under `local` the calendar IS the truth — `Busy::reserve` hands back exactly the
//! interval it booked — so the drift is 0.0 and printing it is a self-check on the
//! reconstruction, not a finding. Under `cloud` the calendar is a PREDICTION: the host
//! books what it expects an operation to take, the device reports what it took, and
//! the gap is the thing worth reading.
//!
//! EVERY INSTRUMENT, since S-139. It was multi-sample nodes only, because a single-sample
//! visit was a `peek` and booked nothing, so those nodes carried stamps the calendar never
//! saw: measured over every node, this read mean 3209 min and worst -9431 min on a quiet
//! local run. That was not misprediction, it was the double-booking S-139 fixed — narrowing
//! the metric around it is what filed the bug as noise for one release. Now that every held
//! visit dispatches, a single-sample node's free-at IS a prediction and belongs here.
//!
//! Trash is still out: `route_to_trash` peeks deliberately (a chute has no queue), so a
//! trash node's free-at was never a claim about anything.
//!
//! Two sources of a legitimately non-zero local figure, both real predictions rather
//! than errors: a scheduler that reserves ahead through `set_free_at` (heft, wfq,
//! coffman, mlfq, cfs), and downtime booked past the end of a node's recorded work.
//! The second is subtracted out here — `Failure::end` is a real release time, so it
//! counts as measured — which is what leaves greedy's local drift at exactly zero.

use super::*;
use crate::graph::NodeCapacity;

/// Per-node gap between the calendar's next-free stamp and the measured one.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Drift {
    /// Mean absolute gap over the nodes that were used at all.
    pub mean_abs: f64,
    /// Largest single gap, signed, and the node holding it.
    pub worst: f64,
    pub node: usize,
}

/// `None` when no reserving node was used — an empty run has nothing to have
/// mispredicted, and neither has one that only ever peeked.
pub(super) fn calendar_drift(
    graph: &Graph,
    experiments: &[Outcome],
    failures: &[Failure],
    busy: &[f64],
) -> Option<Drift> {
    let measured = measured_free_at(experiments, failures, busy.len());
    let gaps: Vec<(usize, f64)> = (0..busy.len())
        .filter(|&n| reserves(graph, n))
        .filter_map(|n| measured[n].map(|m| (n, busy[n] - m)))
        .collect();
    let (node, worst) = *gaps.iter().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
    let mean_abs = gaps.iter().map(|(_, g)| g.abs()).sum::<f64>() / gaps.len() as f64;
    Some(Drift { mean_abs, worst, node })
}

/// Whether a visit to this node books the calendar. Everything but a trash chute does.
fn reserves(graph: &Graph, node: usize) -> bool {
    graph.nodes.get(node).map(|n| n.traits.capacity).is_some_and(|c| c != NodeCapacity::Trash)
}

/// The last time each node demonstrably came free: its latest recorded departure, or
/// the end of a downtime window if that ran later. `None` for a node nothing touched.
fn measured_free_at(experiments: &[Outcome], failures: &[Failure], nodes: usize) -> Vec<Option<f64>> {
    let mut last = vec![None; nodes];
    for dot in experiments.iter().flat_map(|e| e.path.dots.iter()) {
        push_dot_releases(dot, &mut last);
    }
    for f in failures.iter().filter(|f| f.node < nodes) {
        last[f.node] = Some(last[f.node].map_or(f.end, |t: f64| t.max(f.end)));
    }
    last
}

/// Same trailing-stamp offset as `occupancy::push_dot_spans`: `steps[0]` is the storage
/// node assigned at creation, before any stamp exists.
fn push_dot_releases(dot: &crate::paths::DotPath, last: &mut [Option<f64>]) {
    let offset = dot.steps.len().saturating_sub(dot.departures.len());
    for i in 0..dot.departures.len() {
        let Some(&node) = dot.steps.get(i + offset) else { continue };
        if node < last.len() {
            last[node] = Some(last[node].map_or(dot.departures[i], |t: f64| t.max(dot.departures[i])));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Graph::simple` is storage 0, measurement 1, the `MultiSample` pair 2 and 3, and
    /// trash 4 — so this metric reads 0 through 3 and skips 4.
    fn lab() -> Graph {
        Graph::simple(&Parameters::default())
    }

    #[test]
    fn no_work_means_nothing_was_mispredicted() {
        assert!(calendar_drift(&lab(), &[], &[], &[0.0; 5]).is_none());
    }

    /// A trash chute is not a misprediction: `route_to_trash` peeks, so its free-at stamp
    /// was never a claim about when it would be free.
    #[test]
    fn a_trash_node_is_left_out_entirely() {
        let failures = vec![Failure { node: 4, time: 10.0, end: 900.0, latency: None }];
        assert!(calendar_drift(&lab(), &[], &failures, &[0.0; 5]).is_none());
    }

    /// A single-sample node IS read (S-139): it dispatches now, so its free-at is a claim.
    #[test]
    fn a_single_sample_node_is_counted() {
        let failures = vec![Failure { node: 1, time: 10.0, end: 900.0, latency: None }];
        let seen = calendar_drift(&lab(), &[], &failures, &[0.0; 5]).expect("node 1 was used");
        assert_eq!((seen.node, seen.worst), (1, -900.0));
    }

    /// A downtime window running past the node's last visit is a real release, not a
    /// misprediction: the calendar booked it and the stamps cannot show it.
    #[test]
    fn downtime_counts_as_measured_rather_than_as_drift() {
        let failures = vec![Failure { node: 2, time: 10.0, end: 40.0, latency: None }];
        let busy = vec![0.0, 0.0, 40.0, 0.0, 0.0];
        let seen = calendar_drift(&lab(), &[], &failures, &busy).expect("node 2 was used");
        assert_eq!((seen.node, seen.worst), (2, 0.0));
        assert_eq!(seen.mean_abs, 0.0);
    }

    /// The gap is signed and the worst is by magnitude: a calendar predicting a node
    /// free EARLIER than it was is as wrong as one predicting later.
    #[test]
    fn the_worst_gap_is_by_magnitude_and_keeps_its_sign() {
        let failures = vec![
            Failure { node: 2, time: 0.0, end: 100.0, latency: None },
            Failure { node: 3, time: 0.0, end: 10.0, latency: None },
        ];
        let busy = vec![0.0, 0.0, 70.0, 15.0, 0.0];
        let seen = calendar_drift(&lab(), &[], &failures, &busy).expect("both nodes used");
        assert_eq!((seen.node, seen.worst), (2, -30.0));
        assert_eq!(seen.mean_abs, 17.5);
    }
}
