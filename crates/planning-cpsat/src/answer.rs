//! From the solver's clock back to a [`Timetable`]: each instrument's open operations in the order
//! of their starts, each start in minutes (ticks / 10), and the experiments with nothing fixed yet
//! admitted in the order their first retrieval starts. Fixed operations are the run's, not the
//! plan's: they are not named.

use crate::day::Vars;
use crate::grid::{Grid, SCALE};
use crate::shift::Schedule;
use simlab_planning::{Timetable, Visit};
use std::collections::BTreeMap;

/// The schedule a solution gives: each open operation where its literal holds, from its start.
pub(crate) fn decode(vars: &[Option<Vars>], solution: &[i64], base: &Schedule) -> Schedule {
    let mut s = base.clone();
    for (i, v) in vars.iter().enumerate() {
        let Some(v) = v else { continue };
        let on = v.on.iter().find(|(_, l)| l.is_none_or(|l| solution[l as usize] == 1)).expect("one instrument holds");
        (s.node[i], s.start[i], s.end[i]) = (on.0, solution[v.start as usize], solution[v.end as usize]);
    }
    s
}

/// The timetable of schedule `s`: see the module header.
pub(crate) fn timetable(g: &Grid, s: &Schedule, source: &str) -> Timetable {
    let ops = &g.problem.ops;
    let open: Vec<usize> = (0..ops.len()).filter(|&i| g.is_open(i)).collect();
    let mut by_node: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    open.iter().for_each(|&i| by_node.entry(s.node[i]).or_default().push(i));
    let mut t = Timetable::new(source);
    for (n, mut seq) in by_node {
        seq.sort_by_key(|&i| (s.start[i], i));
        seq.into_iter().for_each(|i| t.push(n, ops[i].key, Some(s.start[i] as f64 / SCALE)));
    }
    admission(g, s).into_iter().for_each(|e| t.admit(e));
    t
}

/// The experiments with no fixed operation, by the start of their first retrieval (of their first
/// operation, when they have no retrieval).
fn admission(g: &Grid, s: &Schedule) -> Vec<usize> {
    let mut first: BTreeMap<usize, (bool, i64)> = BTreeMap::new();
    let mut started = std::collections::BTreeSet::new();
    for (i, op) in g.problem.ops.iter().enumerate() {
        if !g.is_open(i) {
            started.insert(op.key.exp);
            continue;
        }
        let at = (op.key.visit != Visit::Retrieve, s.start[i]);
        first.entry(op.key.exp).and_modify(|f| *f = (*f).min(at)).or_insert(at);
    }
    let mut exps: Vec<(i64, usize)> = first.into_iter().filter(|(e, _)| !started.contains(e)).map(|(e, (_, at))| (at, e)).collect();
    exps.sort();
    exps.into_iter().map(|x| x.1).collect()
}
