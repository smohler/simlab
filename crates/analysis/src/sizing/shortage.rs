//! Which kinds of instrument a run was short of: some plate waited for one while EVERY instrument
//! of that kind was occupied (working or under repair), or an experiment waited for room in storage.
//!
//! Waiting alone does not say so. A plate waits for its own storage instrument however many others
//! stand idle, for a minute beside a busy instrument rather than carry the plate five minutes to a
//! free one, and overnight for a closed lab to open; no further instrument ends any of those.

use super::needs::Kind;
use crate::engine::Results;
use crate::graph::{Graph, STORAGE_TRAITS};

type Span = (f64, f64);

/// Minutes that are rounding.
const EPSILON: f64 = 1e-6;

/// For each kind, whether the run was short of it.
pub(super) fn short(kinds: &[Kind], graph: &Graph, r: &Results) -> Vec<bool> {
    let occupied = occupied(graph, r);
    let backlog = r.experiments.iter().any(|o| o.backlog_time > EPSILON);
    let of = |k: &Kind| {
        let nodes: Vec<usize> = graph.nodes.iter().filter(|n| k.holds(n)).map(|n| n.id).collect();
        let full = full(&nodes, &occupied);
        waits(&nodes, r).iter().any(|w| meets(*w, &full)) || (backlog && k.class == STORAGE_TRAITS)
    };
    kinds.iter().map(of).collect()
}

/// When each instrument was working or under repair, merged.
fn occupied(graph: &Graph, r: &Results) -> Vec<Vec<Span>> {
    let mut spans = vec![Vec::new(); graph.nodes.len()];
    for d in r.experiments.iter().flat_map(|o| &o.path.dots) {
        for (i, &node) in d.steps.iter().enumerate() {
            spans[node].push((d.arrivals[i] + d.idles[i], d.departures[i]));
        }
    }
    for f in &r.failures {
        spans[f.node].push((f.time, f.end));
    }
    for b in &r.breakdowns {
        spans[b.node].push((b.start, b.end));
    }
    spans.into_iter().map(merge).collect()
}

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

/// When every one of `nodes` was occupied at once, in order.
fn full(nodes: &[usize], occupied: &[Vec<Span>]) -> Vec<Span> {
    let spans = nodes.iter().flat_map(|&n| &occupied[n]);
    let mut turns: Vec<(f64, i32)> = spans.flat_map(|&(s, e)| [(s, 1), (e, -1)]).collect();
    turns.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let (mut out, mut busy, mut since) = (Vec::new(), 0, 0.0);
    for (t, change) in turns {
        if busy == nodes.len() as i32 && t - since > EPSILON {
            out.push((since, t));
        }
        busy += change;
        since = t;
    }
    merge(out)
}

/// When a plate waited at one of `nodes`.
fn waits(nodes: &[usize], r: &Results) -> Vec<Span> {
    let dots = r.experiments.iter().flat_map(|o| &o.path.dots);
    let visits = dots.flat_map(|d| d.steps.iter().zip(d.arrivals.iter().zip(&d.idles)));
    visits.filter(|(n, (_, idle))| **idle > EPSILON && nodes.contains(n)).map(|(_, (at, idle))| (*at, at + idle)).collect()
}

/// Does `wait` overlap any of `full` (sorted, disjoint)?
fn meets(wait: Span, full: &[Span]) -> bool {
    let i = full.partition_point(|f| f.1 <= wait.0 + EPSILON);
    full.get(i).is_some_and(|f| f.0 < wait.1 - EPSILON)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two instruments, busy 0-10 and 20-30, and 5-25: both at once over 5-10 and 20-25.
    #[test]
    fn full_is_when_every_instrument_is_occupied() {
        let occupied = [vec![(0.0, 10.0), (20.0, 30.0)], vec![(5.0, 25.0)]];
        let both = full(&[0, 1], &occupied);
        assert_eq!(both, [(5.0, 10.0), (20.0, 25.0)]);
        assert_eq!(full(&[0], &occupied), occupied[0]);
        let met = |a, b| meets((a, b), &both);
        assert_eq!([met(0.0, 5.0), met(4.0, 6.0), met(10.0, 20.0), met(12.0, 40.0), met(25.0, 30.0)], [false, true, false, true, false]);
    }

    /// One occupied straight on from another is one span, not a gap of none.
    #[test]
    fn touching_spans_are_one() {
        assert_eq!(merge(vec![(5.0, 8.0), (0.0, 5.0), (9.0, 10.0)]), [(0.0, 8.0), (9.0, 10.0)]);
    }
}
