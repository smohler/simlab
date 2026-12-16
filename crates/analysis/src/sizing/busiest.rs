//! At one load, how the lab's instrument types fared: the one with the greatest busy share, and
//! every one the run was short of, the same notion `--size-lab` grows on (`shortage.rs`: a plate
//! waited while every instrument of that type was occupied). Measured, never graded: the busiest
//! type is only the one with the greatest share, and no row is called a bottleneck or a limit.

use super::grow::busy;
use super::needs::Kind;
use super::shortage::short;
use crate::engine::Results;
use crate::graph::Graph;

/// One type and its busy share of its instruments' minutes, 0-100 (`Results.type_use`, or
/// `class_use` on a lab that types nothing).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Busy {
    pub name: String,
    pub busy_pct: f64,
}

/// The busiest type (ties go to the first the lab holds), and every type the run was short of,
/// busiest first; empty when no plate ever waited with all of a type occupied.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Types {
    pub busiest: Option<Busy>,
    pub short: Vec<Busy>,
}

/// The types of the lab that ran, read off its run.
pub(super) fn of(graph: &Graph, r: &Results) -> Types {
    let kinds = held(graph);
    let all: Vec<Busy> = kinds.iter().map(|k| Busy { name: k.name().into(), busy_pct: busy(k, r) }).collect();
    let busiest = all.iter().cloned().reduce(|a, b| if b.busy_pct > a.busy_pct { b } else { a });
    let mut short: Vec<Busy> = all.into_iter().zip(short(&kinds, graph, r)).filter(|(_, s)| *s).map(|(b, _)| b).collect();
    short.sort_by(|a, b| b.busy_pct.total_cmp(&a.busy_pct));
    Types { busiest, short }
}

/// Every type the lab holds, a class and the type its instruments are given (none, on a lab that
/// types nothing), in the order the lab first holds it.
fn held(graph: &Graph) -> Vec<Kind> {
    let mut found: Vec<Kind> = Vec::new();
    for n in &graph.nodes {
        if !found.iter().any(|k| k.holds(n)) {
            found.push(Kind { class: n.traits, instrument_type: n.instrument_type.clone() });
        }
    }
    found
}
