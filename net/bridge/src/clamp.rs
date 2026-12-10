//! The wall-clock estimate and the loud clamp.
//!
//! POLICY IS SEPARATE FROM MEASUREMENT, and that split is the point. The per-message
//! overhead differs by orders of magnitude between `local` and `docker`, so it must be
//! MEASURED at startup rather than hardcoded — a constant tuned on one transport
//! silently mis-clamps the other. But a measurement needs a live transport, which a
//! unit test cannot have. So [`clamp`] and [`per_experiment_secs`] are pure functions
//! that TAKE the measured overhead, and [`measure_overhead`] is the one function that
//! touches the wire. Every clamp branch — under budget, over budget, below the floor —
//! is therefore a unit test with no I/O.
//!
//! The estimate is deliberately CONSERVATIVE: it charges the critical path once per
//! experiment, i.e. it assumes no cross-experiment parallelism. Over-estimating makes
//! the bridge clamp too eagerly (a run finishes inside its budget); under-estimating
//! makes it blow the budget, which is the failure the budget exists to prevent.

use shared::models::dsl::{StepDsl, WorkflowDsl};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Never clamp below this. A 1-experiment "run" satisfies any budget and measures
/// nothing, so below the floor the answer is an error, not a smaller number.
pub const EXPERIMENT_FLOOR: usize = 10;

/// Kernel messages per workflow step: one assignment out, one result back. The
/// overhead multiplier — wrong here only scales the message term, whereas measuring
/// the overhead itself wrong is what the startup probe exists to avoid.
const MESSAGES_PER_STEP: usize = 2;

/// Fewest probes [`measure_overhead`] accepts. Two, because the FIRST round trip pays
/// connection setup and is discarded: on `local` that one-off dwarfs the steady-state
/// per-message cost and would inflate the estimate by orders of magnitude.
pub const MIN_PROBES: usize = 2;

/// The DSL step parameter carrying a step's simulated-minute duration. Set by
/// `workflow::node`; absent means "however long that instrument takes", which this
/// estimate charges as zero rather than guessing an instrument time it cannot know.
const DURATION_KEY: &str = "duration_min";

/// How many experiments to actually run. `Ok(requested)` means nothing was clamped.
///
/// Linear in the count, which is what makes the inverse exact: the largest affordable
/// count is `floor(budget / per_experiment_secs)`, no search loop.
///
/// A zero-or-negative cost cannot be clamped against (nothing to divide by) and is
/// reported as "fits" — `time_factor = 0` with a free transport really is free. An
/// infinite cost is NOT free and does reach the error path.
pub fn clamp(
    requested: usize,
    per_experiment_secs: f64,
    budget_secs: u64,
) -> Result<usize, String> {
    let budget = budget_secs as f64;
    let free = per_experiment_secs <= 0.0 || per_experiment_secs.is_nan();
    if free || requested as f64 * per_experiment_secs <= budget {
        return Ok(requested);
    }
    let affordable = (budget / per_experiment_secs).floor() as usize;
    if affordable < EXPERIMENT_FLOOR {
        return Err(too_small(per_experiment_secs, budget_secs));
    }
    Ok(affordable.min(requested))
}

/// Names BOTH numbers, because "over budget" alone leaves the operator guessing which
/// of the two to change.
fn too_small(per_experiment_secs: f64, budget_secs: u64) -> String {
    let floor_estimate = EXPERIMENT_FLOOR as f64 * per_experiment_secs;
    format!(
        "estimated {floor_estimate:.1}s for the floor of {EXPERIMENT_FLOOR} experiments \
         ({per_experiment_secs:.3}s each) exceeds the time budget of {budget_secs}s; \
         raise time_budget_secs or lower time_factor"
    )
}

/// Estimated real seconds for ONE experiment: critical path × `time_factor`, plus the
/// experiment's share of the messages × the measured overhead.
///
/// The path is taken over the SAME graph the run executes — the compiled DSL with its
/// labware-inferred edges — not over the submission's declared steps, which have a
/// different edge set (see `workflow.rs`). Since experiments are disjoint components
/// there, the whole-DSL critical path IS the slowest experiment's latency.
pub fn per_experiment_secs(
    dsl: &WorkflowDsl,
    requested: usize,
    time_factor: f64,
    overhead: Duration,
) -> f64 {
    let path_secs = critical_path_min(dsl) * time_factor / 1000.0;
    let messages = (dsl.steps.len() * MESSAGES_PER_STEP) as f64 / requested.max(1) as f64;
    path_secs + messages * overhead.as_secs_f64()
}

/// Longest weighted path through the inferred dependency graph, in simulated minutes.
///
/// Definition order is a valid topological order: `infer_dependencies` only ever pairs
/// `i < j` and makes the LATER step the dependent, so every predecessor index is
/// smaller and one forward pass suffices — no sort, no cycle case.
pub fn critical_path_min(dsl: &WorkflowDsl) -> f64 {
    let preds = predecessors(dsl);
    let mut finish = vec![0.0f64; dsl.steps.len()];
    for (i, step) in dsl.steps.iter().enumerate() {
        let ready = preds[i].iter().map(|&p| finish[p]).fold(0.0, f64::max);
        finish[i] = ready + duration_min(step);
    }
    finish.into_iter().fold(0.0, f64::max)
}

fn predecessors(dsl: &WorkflowDsl) -> Vec<Vec<usize>> {
    let index: HashMap<&str, usize> =
        dsl.steps.iter().enumerate().map(|(i, s)| (s.id.as_str(), i)).collect();
    let mut preds = vec![Vec::new(); dsl.steps.len()];
    for (from, to, _) in dsl.infer_dependencies() {
        if let (Some(&a), Some(&b)) = (index.get(from.as_str()), index.get(to.as_str())) {
            preds[b].push(a);
        }
    }
    preds
}

fn duration_min(step: &StepDsl) -> f64 {
    step.parameters.get(DURATION_KEY).and_then(|v| v.as_f64()).unwrap_or(0.0)
}

/// Measure the per-message overhead of the CHOSEN transport, at startup.
///
/// Generic over the round trip on purpose: `bridge` has no tokio and no client of its
/// own, and every transport in `shared::traits::communication` is `async_trait`, so the
/// only code that can perform a round trip is the run path that already owns a runtime
/// and a connection. It passes one closure that does exactly one send-and-await-reply;
/// this function owns only the timing policy. Keeping it that way is also what makes
/// the policy above testable without a kernel.
///
/// The first probe is discarded (connection setup), so `probes` must be at least
/// [`MIN_PROBES`] and the mean is over `probes - 1` samples.
pub fn measure_overhead(
    probes: usize,
    mut round_trip: impl FnMut() -> Result<(), String>,
) -> Result<Duration, String> {
    if probes < MIN_PROBES {
        return Err(format!("need at least {MIN_PROBES} probes to discard warm-up, got {probes}"));
    }
    round_trip().map_err(|e| format!("overhead probe (warm-up) failed: {e}"))?;
    let started = Instant::now();
    for n in 1..probes {
        round_trip().map_err(|e| format!("overhead probe {n} failed: {e}"))?;
    }
    Ok(started.elapsed() / (probes - 1) as u32)
}

/// The operator-facing NOTE, or `None` when nothing was clamped. Lives here so the CLI
/// and the web print the same sentence from the same two numbers.
pub fn note(requested: usize, run: usize) -> Option<String> {
    (run < requested).then(|| {
        format!("NOTE: time budget clamped this run to {run} of {requested} experiments")
    })
}

#[cfg(test)]
#[path = "clamptests.rs"]
mod clamptests;
