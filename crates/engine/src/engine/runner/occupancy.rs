//! True instrument occupancy: the union of per-node busy intervals over the
//! active span.
//!
//! `facility_utilization` used to be `Σ busy[i] / (n × span)`, but `busy[i]` is
//! the TIMESTAMP a node is next free, not accumulated work. Summing timestamps as
//! if they were durations made the metric read "how late in the span was each node
//! last touched": a node touched once near the end scored nearly the same as one
//! that ran flat out, so the figure saturated in the 60-90% band and barely moved
//! with demand.
//!
//! `busy` is now a `Busy` reservation calendar (`crates/workload/src/paths/calendar.rs`), not a
//! `Vec<f64>`: `visit` calls `Busy::reserve`, which books the interval it takes and
//! keeps `free_at[node]` as the next-free watermark for the schedulers to rank on.
//! The calendar CAN answer "how much work did this node do" — that is
//! `booked_minutes` — so the old numerator is available honestly now. This module
//! still reconstructs from the visit stamps rather than reading it, because
//! `booked_minutes` counts downtime bookings and `set_free_at`'s synthetic
//! `[0, t)` as occupancy, and neither is work.
//!
//! Occupancy is reconstructed from the recorded visit stamps instead. A dot waits
//! `idles[i]` after arriving, so it holds the node over
//! `[arrivals[i] + idles[i], departures[i])`. Per node those intervals are
//! MERGED, not summed: a `MultiSample` instrument hosts many dots at once and is
//! busy once during that window, not once per dot — summing there yields over
//! 100%.

use super::*;

/// One node's busy window.
pub type Span = (f64, f64);

/// Length covered by a set of intervals, overlap counted once.
fn merged_length(spans: &mut [Span]) -> f64 {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut total = 0.0;
    let mut cur: Option<Span> = None;
    for &(s, e) in spans.iter() {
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

/// Collect every occupied interval, bucketed by the node it occupies.
fn collect_spans(experiments: &[Outcome], nodes: usize) -> Vec<Vec<Span>> {
    let mut spans = vec![Vec::new(); nodes];
    for dot in experiments.iter().flat_map(|e| e.path.dots.iter()) {
        push_dot_spans(dot, &mut spans);
    }
    spans
}

/// A dot's visits. `steps[0]` is the storage node assigned at creation, before
/// any stamp is recorded, so the stamp lists trail `steps` by one — zip from the
/// tail to keep each interval on the node it was actually spent at.
fn push_dot_spans(dot: &crate::paths::DotPath, spans: &mut [Vec<Span>]) {
    let offset = dot.steps.len().saturating_sub(dot.arrivals.len());
    for i in 0..dot.arrivals.len() {
        let Some(&node) = dot.steps.get(i + offset) else { continue };
        let start = dot.arrivals[i] + dot.idles.get(i).copied().unwrap_or(0.0);
        if dot.departures[i] > start {
            spans[node].push((start, dot.departures[i]));
        }
    }
}

/// Each node's busy intervals, merged: sorted and disjoint. Computed once for the whole
/// hourly series.
pub(super) fn merged_per_node(graph: &Graph, experiments: &[Outcome]) -> Vec<Vec<Span>> {
    collect_spans(experiments, graph.nodes.len()).into_iter().map(merge).collect()
}

/// `spans` as sorted, disjoint intervals (the groups [`merged_length`] sums).
fn merge(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Span> = Vec::with_capacity(spans.len());
    for (s, e) in spans {
        match out.last_mut() {
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => out.push((s, e)),
        }
    }
    out
}

/// Each node's merged busy minutes: the one pass over the recorded spans that both the facility
/// figure and the per-class figures (`classuse.rs`) are read from.
pub(super) fn node_busy(graph: &Graph, experiments: &[Outcome]) -> Vec<f64> {
    collect_spans(experiments, graph.nodes.len()).iter_mut().map(|s| merged_length(s)).collect()
}

/// Busy minutes per node as a percentage of every node's `span` minutes.
pub(super) fn occupancy_of(busy: &[f64], span: f64) -> f64 {
    (busy.iter().sum::<f64>() / (busy.len() as f64 * span)) * 100.0
}

/// Fraction of instrument-minutes actually spent processing, as a percentage (the reference
/// the timeline's tests compare against; the run itself reads `node_busy`/`occupancy_of`).
#[cfg(test)]
pub(super) fn facility_occupancy(graph: &Graph, experiments: &[Outcome], span: f64) -> f64 {
    if span <= 0.0 || graph.nodes.is_empty() || experiments.is_empty() {
        return 0.0;
    }
    occupancy_of(&node_busy(graph, experiments), span)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merged_length_counts_overlap_once() {
        assert_eq!(merged_length(&mut [(0.0, 10.0), (2.0, 6.0)]), 10.0);
        assert_eq!(merged_length(&mut [(0.0, 4.0), (6.0, 10.0)]), 8.0);
        assert_eq!(merged_length(&mut [(6.0, 10.0), (0.0, 4.0)]), 8.0, "unsorted input");
        assert_eq!(merged_length(&mut []), 0.0);
    }

    #[test]
    fn occupancy_is_zero_for_a_degenerate_span_or_no_work() {
        let params = Parameters::default();
        let graph = Graph::simple(&params);
        assert_eq!(facility_occupancy(&graph, &[], 100.0), 0.0);
    }

    /// Two nodes, one busy for half the span: 25% of the facility's minutes.
    #[test]
    fn occupancy_is_busy_minutes_over_instrument_minutes() {
        let mut spans: [Vec<Span>; 2] = [vec![(0.0, 50.0)], Vec::new()];
        let busy: f64 = spans.iter_mut().map(|s| merged_length(s)).sum();
        assert_eq!((busy / (2.0 * 100.0)) * 100.0, 25.0);
    }

    /// A union has the same length merged into intervals as summed in one pass.
    #[test]
    fn merged_intervals_hold_the_merged_length() {
        let spans = vec![(6.0, 10.0), (0.0, 4.0), (3.0, 5.0)];
        let merged = merge(spans.clone());
        assert_eq!(merged, [(0.0, 5.0), (6.0, 10.0)]);
        assert_eq!(merged.iter().map(|(s, e)| e - s).sum::<f64>(), merged_length(&mut spans.clone()));
    }
}
