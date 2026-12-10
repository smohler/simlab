//! How busy the lab was hour by hour: each sample is one hour's own share, never an average since
//! the start. It used to be the running mean over `[0, t]`, which flattens as `t` grows whatever
//! the lab does, so a night with no work in it did not show (user, 2026-11-30).
//!
//! Read off the same merged spans and the same classes and types as `classuse.rs`, so the
//! minutes-weighted mean of the hours IS `facility_utilization`, each class's IS its `class_use`
//! and each type's its `type_use`.

use super::groups::{classes, types, Group};
use super::*;

/// Minutes per sample.
const HOUR: f64 = 60.0;

/// `[start, end)` of sample `k`; the last one ends on `span`, however short.
fn window(k: usize, span: f64) -> (f64, f64) {
    let start = k as f64 * HOUR;
    (start, (start + HOUR).min(span))
}

/// Busy minutes in each hour over `spans` (one node's, sorted and disjoint), added to `hours`.
fn add_spans(spans: &[occupancy::Span], span: f64, hours: &mut [f64]) {
    for &(s, e) in spans {
        let mut k = (s / HOUR) as usize;
        while k < hours.len() && window(k, span).0 < e {
            let (from, to) = window(k, span);
            hours[k] += (e.min(to) - s.max(from)).max(0.0);
            k += 1;
        }
    }
}

/// One group's busy minutes in each hour, and how many instruments it has.
fn group_hours(g: &Group, merged: &[Vec<occupancy::Span>], span: f64, n: usize) -> Held {
    let mut hours = vec![0.0; n];
    for &id in &g.members {
        add_spans(&merged[id], span, &mut hours);
    }
    (hours, g.members.len())
}

type Held = (Vec<f64>, usize);

/// The facility's busy share in each hour of the run, whole, by class (`class_use`'s order) and by
/// type (`type_use`'s). Empty for a degenerate span or no work.
pub(super) fn sample_timeline(graph: &Graph, experiments: &[Outcome], span: f64) -> Vec<MetricSample> {
    if span <= 0.0 || experiments.is_empty() {
        return Vec::new();
    }
    let merged = occupancy::merged_per_node(graph, experiments);
    let n = (span / HOUR).ceil() as usize;
    let held = |groups: Vec<Group>| -> Vec<Held> { groups.iter().map(|g| group_hours(g, &merged, span, n)).collect() };
    let (by_class, by_type) = (held(classes(graph)), held(types(graph)));
    (0..n).map(|k| sample(k, span, &by_class, &by_type)).collect()
}

fn sample(k: usize, span: f64, by_class: &[Held], by_type: &[Held]) -> MetricSample {
    let (start, end) = window(k, span);
    let pct = |busy: f64, members: usize| busy / (members as f64 * (end - start)) * 100.0;
    let shares = |held: &[Held]| held.iter().map(|(hours, members)| pct(hours[k], *members)).collect();
    let (busy, all) = by_class.iter().fold((0.0, 0), |(b, m), (hours, members)| (b + hours[k], m + members));
    MetricSample {
        t: end,
        utilization: pct(busy, all),
        classes: shares(by_class),
        types: shares(by_type),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demand;
    use crate::scheduler::Random;

    fn sampled() -> (Graph, Results, Vec<MetricSample>) {
        let p = Parameters::default();
        let g = Graph::build(&p);
        let events = demand::generate(&p, 42);
        let r = super::super::run(&g, &p, &events, 42, &Random);
        let series = sample_timeline(&g, &r.experiments, r.sim_span);
        (g, r, series)
    }

    /// Each sample's width in minutes.
    fn widths(series: &[MetricSample]) -> Vec<f64> {
        series.iter().scan(0.0, |from, s| Some(s.t - std::mem::replace(from, s.t))).collect()
    }

    #[test]
    fn degenerate_inputs_yield_empty_series() {
        let g = Graph::simple(&Parameters::default());
        assert!(sample_timeline(&g, &[], 100.0).is_empty(), "no experiments");
    }

    /// Busy 30-150 over a 170-minute run: half of the first hour, all of the second, and 30 of the
    /// last window's 50 minutes.
    #[test]
    fn a_span_is_split_over_the_hours_it_covers() {
        let mut hours = vec![0.0; 3];
        add_spans(&[(30.0, 150.0)], 170.0, &mut hours);
        assert_eq!(hours, [30.0, 60.0, 30.0]);
        let last = sample(2, 170.0, &[(hours, 1)], &[]);
        assert_eq!((last.t, last.utilization, last.classes), (170.0, 60.0, vec![60.0]));
    }

    /// The defect this replaces: an idle hour reads 0, however busy the hours before it were.
    #[test]
    fn an_idle_hour_reads_zero() {
        let mut hours = vec![0.0; 3];
        add_spans(&[(0.0, 60.0), (120.0, 180.0)], 180.0, &mut hours);
        let series: Vec<f64> = (0..3).map(|k| sample(k, 180.0, &[(hours.clone(), 1)], &[]).utilization).collect();
        assert_eq!(series, [100.0, 0.0, 100.0]);
    }

    #[test]
    fn samples_are_hourly_and_end_on_the_span() {
        let (_, r, series) = sampled();
        assert_eq!(series.len(), (r.sim_span / 60.0).ceil() as usize);
        assert_eq!(series.last().unwrap().t, r.sim_span);
        assert!(series.iter().all(|s| (0.0..=100.0 + 1e-9).contains(&s.utilization)));
    }

    /// The hours add up to the run's own figures, whole and by class.
    #[test]
    fn the_hours_average_to_the_runs_own_figures() {
        let (g, r, series) = sampled();
        let mean = |f: &dyn Fn(&MetricSample) -> f64| series.iter().zip(widths(&series)).map(|(s, w)| f(s) * w).sum::<f64>() / r.sim_span;
        let whole = occupancy::facility_occupancy(&g, &r.experiments, r.sim_span);
        assert!((mean(&|s| s.utilization) - whole).abs() < 1e-6);
        assert_eq!(series[0].classes.len(), r.class_use.len());
        let busy = occupancy::node_busy(&g, &r.experiments);
        for (i, c) in classuse::class_use(&g, &busy, r.sim_span).iter().enumerate() {
            assert!((mean(&|s| s.classes[i]) - c.busy_pct).abs() < 1e-6, "{}", c.class);
        }
    }
}
