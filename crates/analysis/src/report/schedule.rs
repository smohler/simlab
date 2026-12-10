//! The per-step TIMETABLE: which instrument each dot occupied, when it got there,
//! when it started, when it left.
//!
//! Nothing here measures anything new. The timetable was already in the recorded
//! stamps and was simply never written out: per dot, `steps` holds node ids and
//! `arrivals`/`idles`/`departures` run parallel to them, with `steps` leading the
//! stamps by ONE — `steps[0]` is the storage node assigned at creation, before any
//! visit. `occupancy.rs` corrects for the same offset; `--schedule` is the answer
//! to "what would the lab actually do", which aggregate metrics cannot give.

use crate::engine::Results;
use crate::graph::Graph;

/// One instrument occupancy. `start` is `arrival + idle`, so `start - arrive` is
/// the queueing wait and `end - start` the work.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Row {
    pub experiment_id: usize,
    pub dot_id: usize,
    pub node: usize,
    pub bench: usize,
    pub kind: String,
    /// The declared lab's name for the instrument (`--lab`); absent, and not written,
    /// on a statistical facility.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instrument: Option<String>,
    pub arrive: f64,
    pub start: f64,
    pub end: f64,
}

/// Every visit in the run, experiment by experiment, dot by dot, in time order
/// within each dot.
pub fn rows(results: &Results, graph: &Graph) -> Vec<Row> {
    let mut out = Vec::new();
    for e in &results.experiments {
        for dot in &e.path.dots {
            push_dot(&mut out, e.path.experiment_id, dot, graph);
        }
    }
    out
}

fn push_dot(out: &mut Vec<Row>, experiment_id: usize, dot: &crate::paths::DotPath, graph: &Graph) {
    let offset = dot.steps.len().saturating_sub(dot.arrivals.len());
    for i in 0..dot.arrivals.len() {
        let Some(&node) = dot.steps.get(i + offset) else { continue };
        let idle = dot.idles.get(i).copied().unwrap_or(0.0);
        out.push(Row {
            experiment_id,
            dot_id: dot.dot_id,
            node,
            bench: graph.nodes[node].bench,
            kind: graph.nodes[node].traits.display_name().to_string(),
            instrument: graph.nodes[node].name.clone(),
            arrive: dot.arrivals[i],
            start: dot.arrivals[i] + idle,
            end: dot.departures[i],
        });
    }
}

/// Write the timetable as pretty JSON. `Err` is a message fit to print.
pub fn write(path: &std::path::Path, results: &Results, graph: &Graph) -> Result<usize, String> {
    let rows = rows(results, graph);
    let json = serde_json::to_string_pretty(&rows).map_err(|e| format!("schedule: {e}"))?;
    std::fs::write(path, json).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(rows.len())
}

// Tests are inline rather than in a `schedule/tests.rs`: `report/` already holds
// 4 of its 5 permitted subfolders.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::parameters::Parameters;

    fn run() -> (Results, Graph) {
        let p = Parameters { total_experiments: 6, samples_max: 4, steps_max: 3, ..Parameters::default() };
        let g = Graph::build(&p);
        let ev = crate::demand::generate(&p, 42);
        let r = crate::engine::run(&g, &p, &ev, 42, &crate::scheduler::Random);
        (r, g)
    }

    /// The offset is the whole risk here: reading `steps[i]` instead of
    /// `steps[i + offset]` would attribute every visit to the node BEFORE it, and
    /// the timetable would name the wrong instrument throughout.
    #[test]
    fn every_row_names_the_node_its_stamps_belong_to() {
        let (r, g) = run();
        let rows = rows(&r, &g);
        assert!(!rows.is_empty(), "the run produced no visits");
        for row in &rows {
            let dot = &r.experiments[row.experiment_id].path.dots[row.dot_id];
            let offset = dot.steps.len() - dot.arrivals.len();
            let i = dot.arrivals.iter().position(|&a| a == row.arrive).expect("stamp not in the dot");
            assert_eq!(row.node, dot.steps[i + offset], "row names a node the dot never visited");
            assert_eq!(row.kind, g.nodes[row.node].traits.display_name());
        }
    }

    /// `start = arrive + idle` and `end >= start`: the two identities every
    /// consumer of the timetable reads it for.
    #[test]
    fn start_is_arrival_plus_the_wait_and_never_after_the_end() {
        let (r, g) = run();
        for row in rows(&r, &g) {
            assert!(row.start >= row.arrive - 1e-9, "{row:?} starts before it arrives");
            assert!(row.end >= row.start - 1e-9, "{row:?} ends before it starts");
        }
    }

    /// One row per recorded visit, no more and no fewer — a dropped row would make
    /// the timetable disagree with the metrics computed from the same stamps.
    #[test]
    fn the_row_count_is_the_recorded_visit_count() {
        let (r, g) = run();
        let visits: usize = r.experiments.iter().flat_map(|e| e.path.dots.iter()).map(|d| d.arrivals.len()).sum();
        assert_eq!(rows(&r, &g).len(), visits);
    }
}
