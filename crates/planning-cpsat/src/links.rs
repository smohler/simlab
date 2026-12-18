//! Precedence with transit. Operation `b` starts no earlier than each predecessor `a`'s end, plus,
//! when a plate travels from `a` to `b`, the transit between their instruments: none on one
//! instrument, `within` on one bench, `between` across benches. As a linear bound:
//!
//! `start(b) >= end(a) + within * moved + (between - within) * far`
//!
//! where `moved` holds exactly when the two instruments differ and `far` exactly when their benches
//! do (each by `Model::nonzero_iff` on the difference of node ids, or of benches). A literal is
//! made only when the candidates leave the answer open; otherwise it is the constant it must be.

use crate::day::Build;
use crate::model::Lin;

/// What the candidates of `a` and `b` say about `f(node(a)) != f(node(b))`: `Some(always)` when
/// every pair agrees, `None` when it depends on the choice.
fn settled(a: &[usize], b: &[usize], f: impl Fn(usize) -> i64) -> Option<bool> {
    let differ: Vec<bool> = a.iter().flat_map(|&x| b.iter().map(move |&y| (x, y))).map(|(x, y)| f(x) != f(y)).collect();
    match (differ.iter().all(|&d| d), differ.iter().any(|&d| d)) {
        (true, _) => Some(true),
        (false, false) => Some(false),
        (false, true) => None,
    }
}

impl Build<'_, '_> {
    /// The bounds on open operation `b`'s start from its predecessors.
    pub fn links(&mut self, b: usize) {
        let start = Lin::var(self.vars[b].as_ref().expect("open").start);
        for after in self.g.problem.ops[b].after.clone() {
            let mut gap = start.clone().minus(&self.end(after.op));
            if after.travel {
                gap = gap.minus(&self.transit(after.op, b));
            }
            self.m.at_least_zero(&gap, &[]);
        }
    }

    /// The transit from `a`'s instrument to `b`'s, as an expression.
    fn transit(&mut self, a: usize, b: usize) -> Lin {
        let (within, between) = (crate::grid::ticks(self.g.problem.within), crate::grid::ticks(self.g.problem.between));
        let mut t = Lin::default();
        if within != 0 {
            self.add_if(&mut t, within, a, b, |n| n as i64);
        }
        if between != within {
            let g = self.g;
            self.add_if(&mut t, between - within, a, b, |n| g.bench(n));
        }
        t
    }

    /// Adds `coeff` to `t` when `f` of the two instruments differs: a constant when the
    /// candidates settle it, else a literal tied to it.
    fn add_if(&mut self, t: &mut Lin, coeff: i64, a: usize, b: usize, f: impl Fn(usize) -> i64 + Copy) {
        match settled(&self.g.nodes(a), &self.g.nodes(b), f) {
            Some(differ) => t.offset += coeff * i64::from(differ),
            None => {
                let lit = self.m.boolean(f(self.s.node[a]) != f(self.s.node[b]));
                let diff = self.of_node(a, f).minus(&self.of_node(b, f));
                self.m.nonzero_iff(lit, &diff);
                t.terms.push((lit, coeff));
            }
        }
    }
}
