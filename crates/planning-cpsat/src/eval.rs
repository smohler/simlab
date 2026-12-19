//! Test-only: does an assignment satisfy a model? It reads the constraints back out of the
//! encoded model, so a test can prove the starting solution complete and feasible without OR-tools.

use crate::proto::{Constraint, ConstraintProto, CpModelProto, LinearExpressionProto};

fn lit(values: &[i64], l: i32) -> bool {
    if l >= 0 { values[l as usize] == 1 } else { values[(-l - 1) as usize] == 0 }
}

fn expr(values: &[i64], e: &LinearExpressionProto) -> i64 {
    e.vars.iter().zip(&e.coeffs).map(|(&v, &c)| c * values[v as usize]).sum::<i64>() + e.offset
}

fn in_domain(x: i64, domain: &[i64]) -> bool {
    domain.chunks(2).any(|d| d[0] <= x && x <= d[1])
}

/// The model's objective at `values`.
pub(crate) fn objective(m: &CpModelProto, values: &[i64]) -> i64 {
    m.objective.as_ref().map_or(0, |o| o.vars.iter().zip(&o.coeffs).map(|(&v, &c)| c * values[v as usize]).sum())
}

/// `Err` names the first variable or constraint `values` breaks.
pub(crate) fn check(m: &CpModelProto, values: &[i64]) -> Result<(), String> {
    if values.len() != m.variables.len() {
        return Err(format!("{} values for {} variables", values.len(), m.variables.len()));
    }
    if let Some(v) = (0..values.len()).find(|&v| !in_domain(values[v], &m.variables[v].domain)) {
        return Err(format!("variable {v} = {} is outside its domain", values[v]));
    }
    match (0..m.constraints.len()).find(|&c| !holds(m, values, &m.constraints[c])) {
        Some(c) => Err(format!("constraint {c} is broken: {:?}", m.constraints[c])),
        None => Ok(()),
    }
}

fn holds(m: &CpModelProto, values: &[i64], c: &ConstraintProto) -> bool {
    if !c.enforcement_literal.iter().all(|&l| lit(values, l)) {
        return true;
    }
    match c.constraint.as_ref().expect("a constraint") {
        Constraint::Linear(l) => in_domain(l.vars.iter().zip(&l.coeffs).map(|(&v, &k)| k * values[v as usize]).sum(), &l.domain),
        Constraint::Interval(iv) => {
            let at = |e: &Option<LinearExpressionProto>| expr(values, e.as_ref().expect("set"));
            at(&iv.start) + at(&iv.size) == at(&iv.end)
        }
        Constraint::NoOverlap(n) => disjoint(&present(m, values, &n.intervals)),
        Constraint::LinMax(a) => expr(values, a.target.as_ref().expect("set")) == a.exprs.iter().map(|e| expr(values, e)).max().expect("one"),
        Constraint::ExactlyOne(b) => b.literals.iter().filter(|&&l| lit(values, l)).count() == 1,
    }
}

/// The present intervals among `ivs`, as `(start, end)`.
fn present(m: &CpModelProto, values: &[i64], ivs: &[i32]) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    for &i in ivs {
        let c = &m.constraints[i as usize];
        if let (true, Some(Constraint::Interval(iv))) = (c.enforcement_literal.iter().all(|&l| lit(values, l)), &c.constraint) {
            out.push((expr(values, iv.start.as_ref().expect("set")), expr(values, iv.end.as_ref().expect("set"))));
        }
    }
    out
}

fn disjoint(ivs: &[(i64, i64)]) -> bool {
    let mut sorted = ivs.to_vec();
    sorted.sort();
    sorted.windows(2).all(|w| w[0].1 <= w[1].0)
}
