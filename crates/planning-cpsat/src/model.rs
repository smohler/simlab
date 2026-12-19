//! A CP-SAT model under construction, with a value for EVERY variable as it is made: the finished
//! model carries a complete starting solution, which the solver keeps only when it is complete
//! and feasible (an incomplete one is discarded and the search starts from nothing).

use crate::proto::{
    BoolArgumentProto, Constraint, ConstraintProto, CpModelProto, CpObjectiveProto, IntegerVariableProto,
    IntervalConstraintProto, LinearArgumentProto, LinearConstraintProto, LinearExpressionProto, NoOverlapConstraintProto,
    PartialVariableAssignment,
};

/// Wider than any difference the planner compares (node ids, benches): "not zero" is `[-BIG, -1] ∪ [1, BIG]`.
const BIG: i64 = 1 << 40;

/// A linear expression `sum(coeff * var) + offset`.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Lin {
    pub terms: Vec<(i32, i64)>,
    pub offset: i64,
}

impl Lin {
    pub fn constant(offset: i64) -> Self {
        Self { terms: Vec::new(), offset }
    }

    pub fn var(v: i32) -> Self {
        Self { terms: vec![(v, 1)], offset: 0 }
    }

    /// `self - other`.
    pub fn minus(mut self, other: &Lin) -> Self {
        self.terms.extend(other.terms.iter().map(|&(v, c)| (v, -c)));
        self.offset -= other.offset;
        self
    }

    fn proto(&self) -> LinearExpressionProto {
        LinearExpressionProto { vars: self.terms.iter().map(|t| t.0).collect(), coeffs: self.terms.iter().map(|t| t.1).collect(), offset: self.offset }
    }
}

/// The model and its starting solution, one value per variable.
#[derive(Debug, Default)]
pub(crate) struct Model {
    proto: CpModelProto,
    hint: Vec<i64>,
}

/// The negation of literal `lit`.
pub(crate) fn not(lit: i32) -> i32 {
    -lit - 1
}

impl Model {
    /// A new variable in `[lo, hi]`, starting at `hint`.
    pub fn var(&mut self, lo: i64, hi: i64, hint: i64) -> i32 {
        self.proto.variables.push(IntegerVariableProto { domain: vec![lo, hi] });
        self.hint.push(hint);
        (self.hint.len() - 1) as i32
    }

    /// A new Boolean, starting at `hint`.
    pub fn boolean(&mut self, hint: bool) -> i32 {
        self.var(0, 1, i64::from(hint))
    }

    fn add(&mut self, c: Constraint, enforce: &[i32]) -> i32 {
        self.proto.constraints.push(ConstraintProto { enforcement_literal: enforce.to_vec(), constraint: Some(c) });
        (self.proto.constraints.len() - 1) as i32
    }

    /// `e` lies in the union of the closed intervals `domain` (flattened, sorted), when `enforce`.
    pub fn within(&mut self, e: &Lin, domain: &[i64], enforce: &[i32]) {
        let domain = domain.iter().map(|d| d - e.offset).collect();
        let linear = LinearConstraintProto { vars: e.terms.iter().map(|t| t.0).collect(), coeffs: e.terms.iter().map(|t| t.1).collect(), domain };
        self.add(Constraint::Linear(linear), enforce);
    }

    /// `e >= 0`, when `enforce`.
    pub fn at_least_zero(&mut self, e: &Lin, enforce: &[i32]) {
        self.within(e, &[0, BIG], enforce);
    }

    /// `lit` holds exactly when `e` is not zero.
    pub fn nonzero_iff(&mut self, lit: i32, e: &Lin) {
        self.within(e, &[-BIG, -1, 1, BIG], &[lit]);
        self.within(e, &[0, 0], &[not(lit)]);
    }

    /// `end == start + size`, an interval for `NoOverlap` present when `present` holds (always, for `None`).
    pub fn interval(&mut self, start: i32, size: i64, end: i32, present: Option<i32>) -> i32 {
        let iv = IntervalConstraintProto { start: Some(Lin::var(start).proto()), end: Some(Lin::var(end).proto()), size: Some(Lin::constant(size).proto()) };
        self.add(Constraint::Interval(iv), present.as_slice())
    }

    pub fn no_overlap(&mut self, intervals: Vec<i32>) {
        self.add(Constraint::NoOverlap(NoOverlapConstraintProto { intervals }), &[]);
    }

    pub fn exactly_one(&mut self, literals: Vec<i32>) {
        self.add(Constraint::ExactlyOne(BoolArgumentProto { literals }), &[]);
    }

    /// `target == max(exprs)`.
    pub fn max_of(&mut self, target: i32, exprs: &[Lin]) {
        let arg = LinearArgumentProto { target: Some(Lin::var(target).proto()), exprs: exprs.iter().map(Lin::proto).collect() };
        self.add(Constraint::LinMax(arg), &[]);
    }

    /// Minimise the sum of `vars`.
    pub fn minimize(&mut self, vars: Vec<i32>) {
        let coeffs = vec![1; vars.len()];
        self.proto.objective = Some(CpObjectiveProto { vars, coeffs });
    }

    /// The starting value of `var`.
    pub fn hint_of(&self, var: i32) -> i64 {
        self.hint[var as usize]
    }

    /// The finished model, its starting solution complete.
    pub fn finish(mut self) -> CpModelProto {
        let vars = (0..self.hint.len() as i32).collect();
        self.proto.solution_hint = Some(PartialVariableAssignment { vars, values: self.hint });
        self.proto
    }
}

#[cfg(test)]
#[path = "modeltests.rs"]
mod tests;
