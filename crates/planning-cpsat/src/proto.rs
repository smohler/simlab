//! The part of CP-SAT's wire format this planner speaks: `CpModelProto` and the constraints it
//! uses, the solver's `SatParameters` it sets, and the `CpSolverResponse` it reads. Field tags are
//! OR-tools' own (`ortools/sat/cp_model.proto`, `sat_parameters.proto`); a field left out here is
//! simply never sent, and one in a response that is not declared is skipped by the decoder.
//!
//! A literal is a variable's index, or `-index - 1` for its negation (CP-SAT's convention).

/// A model: its variables, constraints, objective and starting solution.
#[derive(Clone, PartialEq, prost::Message)]
pub struct CpModelProto {
    #[prost(message, repeated, tag = "2")]
    pub variables: Vec<IntegerVariableProto>,
    #[prost(message, repeated, tag = "3")]
    pub constraints: Vec<ConstraintProto>,
    #[prost(message, optional, tag = "4")]
    pub objective: Option<CpObjectiveProto>,
    #[prost(message, optional, tag = "6")]
    pub solution_hint: Option<PartialVariableAssignment>,
}

/// A variable's domain: a sorted list of disjoint closed intervals, flattened `[lo, hi, lo, hi, ...]`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct IntegerVariableProto {
    #[prost(int64, repeated, tag = "2")]
    pub domain: Vec<i64>,
}

/// One constraint, enforced only when every `enforcement_literal` holds.
#[derive(Clone, PartialEq, prost::Message)]
pub struct ConstraintProto {
    #[prost(int32, repeated, tag = "2")]
    pub enforcement_literal: Vec<i32>,
    #[prost(oneof = "Constraint", tags = "12, 19, 20, 27, 29")]
    pub constraint: Option<Constraint>,
}

/// The constraints the planner uses.
#[derive(Clone, PartialEq, prost::Oneof)]
pub enum Constraint {
    /// `sum(coeffs * vars)` lies in `domain`.
    #[prost(message, tag = "12")]
    Linear(LinearConstraintProto),
    /// `start + size == end`, and the interval exists (for `NoOverlap`) when enforced.
    #[prost(message, tag = "19")]
    Interval(IntervalConstraintProto),
    /// The intervals (indices of interval constraints) never overlap.
    #[prost(message, tag = "20")]
    NoOverlap(NoOverlapConstraintProto),
    /// `target == max(exprs)`.
    #[prost(message, tag = "27")]
    LinMax(LinearArgumentProto),
    /// Exactly one of the literals holds.
    #[prost(message, tag = "29")]
    ExactlyOne(BoolArgumentProto),
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct BoolArgumentProto {
    #[prost(int32, repeated, tag = "1")]
    pub literals: Vec<i32>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct LinearConstraintProto {
    #[prost(int32, repeated, tag = "1")]
    pub vars: Vec<i32>,
    #[prost(int64, repeated, tag = "2")]
    pub coeffs: Vec<i64>,
    #[prost(int64, repeated, tag = "3")]
    pub domain: Vec<i64>,
}

/// `sum(coeffs * vars) + offset`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct LinearExpressionProto {
    #[prost(int32, repeated, tag = "1")]
    pub vars: Vec<i32>,
    #[prost(int64, repeated, tag = "2")]
    pub coeffs: Vec<i64>,
    #[prost(int64, tag = "3")]
    pub offset: i64,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct LinearArgumentProto {
    #[prost(message, optional, tag = "1")]
    pub target: Option<LinearExpressionProto>,
    #[prost(message, repeated, tag = "2")]
    pub exprs: Vec<LinearExpressionProto>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct IntervalConstraintProto {
    #[prost(message, optional, tag = "4")]
    pub start: Option<LinearExpressionProto>,
    #[prost(message, optional, tag = "5")]
    pub end: Option<LinearExpressionProto>,
    #[prost(message, optional, tag = "6")]
    pub size: Option<LinearExpressionProto>,
}

#[derive(Clone, PartialEq, prost::Message)]
pub struct NoOverlapConstraintProto {
    #[prost(int32, repeated, tag = "1")]
    pub intervals: Vec<i32>,
}

/// Minimise `sum(coeffs * vars)`.
#[derive(Clone, PartialEq, prost::Message)]
pub struct CpObjectiveProto {
    #[prost(int32, repeated, tag = "1")]
    pub vars: Vec<i32>,
    #[prost(int64, repeated, tag = "4")]
    pub coeffs: Vec<i64>,
}

/// The starting solution: a value for each listed variable.
#[derive(Clone, PartialEq, prost::Message)]
pub struct PartialVariableAssignment {
    #[prost(int32, repeated, tag = "1")]
    pub vars: Vec<i32>,
    #[prost(int64, repeated, tag = "2")]
    pub values: Vec<i64>,
}

/// The solver's parameters this planner sets (a proto2 message: an unset field keeps its default).
#[derive(Clone, PartialEq, prost::Message)]
pub struct SatParameters {
    #[prost(int32, optional, tag = "31")]
    pub random_seed: Option<i32>,
    #[prost(bool, optional, tag = "41")]
    pub log_search_progress: Option<bool>,
    #[prost(double, optional, tag = "67")]
    pub max_deterministic_time: Option<f64>,
    #[prost(bool, optional, tag = "86")]
    pub cp_model_presolve: Option<bool>,
    #[prost(bool, optional, tag = "136")]
    pub interleave_search: Option<bool>,
    #[prost(int32, optional, tag = "206")]
    pub num_workers: Option<i32>,
}

/// What the solver answers: its status, the best solution found and its objective.
#[derive(Clone, PartialEq, prost::Message)]
pub struct CpSolverResponse {
    #[prost(int32, tag = "1")]
    pub status: i32,
    #[prost(int64, repeated, tag = "2")]
    pub solution: Vec<i64>,
    #[prost(double, tag = "3")]
    pub objective_value: f64,
    #[prost(double, tag = "4")]
    pub best_objective_bound: f64,
    /// Why, for a model the solver refuses.
    #[prost(string, tag = "20")]
    pub solution_info: String,
}

/// `CpSolverStatus`: the model is malformed; a solution was found (and proven optimal, for `OPTIMAL`).
pub const MODEL_INVALID: i32 = 1;
pub const FEASIBLE: i32 = 2;
pub const OPTIMAL: i32 = 4;
