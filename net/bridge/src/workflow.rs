//! Submitted experiment graphs → net's workflow DSL.
//!
//! The two graph formats do NOT line up. The host declares order EXPLICITLY
//! (`Step::deps`, validated strictly backwards); net has no `dependencies` field
//! at all and infers an edge for **every pair i<j that shares labware**
//! (`dsl::WorkflowDsl::infer_dependencies`). So the obvious mapping — host
//! `samples` onto net `labware` — invents edges: two stages that both touch
//! sample 3 with no dep between them come out serialized, the distributed run
//! loses the parallelism the in-memory run has, and the symptom reads as
//! "distributed is slower" rather than "the translation is wrong".
//!
//! Encoding, chosen because it changes NEITHER repo: each declared edge becomes
//! one synthetic labware token named for BOTH endpoints, and the real samples
//! ride in `parameters`, which inference never looks at. Two steps' labware then
//! intersects **iff** the host declared that exact dep — no closure, no false
//! sibling edges. Net treats definition order as precedence and host deps point
//! strictly backwards, so emitting in host index order preserves direction.
//!
//! `duration` is carried as `parameters.duration_min` in **simulated minutes**.
//! Multiplying by `time_factor` happens once, where the device sleep is set —
//! two conversion sites is how a factor silently gets applied twice.
//!
//! A step that declares NO duration emits no `duration_min` at all. It briefly got
//! the host's per-slot mean instead (T-242), because the guest computed
//! `execution_efficiency` and `facility_utilization` off its own re-enactment and
//! reported both as exactly 0.0% without one. That conversion is deleted (S-21) and
//! the host engine owns those metrics, so there is no longer a number to prop up —
//! and a mean is not what any device should execute. Real per-operation durations
//! reach the device through the transport (S-38), drawn by `distributions.rs`.

use shared::models::dsl::{StepDsl, WorkflowDsl};
use shared::models::operation::Operation;
use std::collections::HashMap;

pub const WORKFLOW_NAME: &str = "simlab-submission";

/// MIRRORED rather than shared, like `input::Facility`: importing the host's
/// `protocol::Submission` would mean a `simlab` path dep, i.e. the coupling this
/// boundary exists to break. Unknown fields are tolerated on purpose — the host
/// adding a field must not break an older bridge.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Submission {
    pub experiments: Vec<Protocol>,
}

/// `steps` are the PROCESSING stages only; retrieve, measurement and the return
/// to storage are implicit host-side (`dag::wrap` adds them), so this module has
/// to emit all three EXPLICITLY or the distributed graph is a different graph.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Protocol {
    pub samples: usize,
    pub steps: Vec<Step>,
    #[serde(default)]
    pub submit_time: f64,
    #[serde(default)]
    pub priority: u8,
    #[serde(default)]
    pub deadline: Option<f64>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Step {
    pub kind: String,
    pub samples: Vec<u16>,
    pub deps: Vec<usize>,
    /// Omitted (or 0.0) means "however long that instrument takes", so it is left
    /// out of `parameters` entirely rather than sent as a zero-length sleep.
    #[serde(default)]
    pub duration: f64,
}

/// Submission text straight to a workflow.
pub fn from_json(text: &str) -> Result<WorkflowDsl, String> {
    let sub: Submission =
        serde_json::from_str(text).map_err(|e| format!("experiments file: {e}"))?;
    workflow(&sub)
}

/// Every experiment in one `WorkflowDsl`. They are independent components: step
/// ids AND dep tokens are namespaced by experiment index, without which two
/// experiments declaring the same edge would share a token and net would infer a
/// dependency across experiments that no host run has.
pub fn workflow(sub: &Submission) -> Result<WorkflowDsl, String> {
    if sub.experiments.is_empty() {
        return Err("submission declares no experiments".to_string());
    }
    let mut steps = Vec::new();
    for (e, p) in sub.experiments.iter().enumerate() {
        steps.extend(protocol_steps(e, p).map_err(|m| format!("experiment {e}: {m}"))?);
    }
    Ok(WorkflowDsl::new(WORKFLOW_NAME.to_string(), steps))
}

/// retrieve → the declared stages → measurement → return to storage. The three
/// implicit stages carry no duration: the host's `dag::wrap` leaves theirs at 0.0
/// meaning "draw from the instrument", and that draw is the host's to make and to
/// send (S-38), not this module's to approximate.
fn protocol_steps(e: usize, p: &Protocol) -> Result<Vec<StepDsl>, String> {
    validate(p)?;
    let all = fan(p.samples);
    let mut steps = vec![node(e, 0, Operation::Wait, &all, 0.0)];
    for (i, s) in p.steps.iter().enumerate() {
        steps.push(node(e, i + 1, operation(&s.kind)?, &s.samples, s.duration));
    }
    let measure = p.steps.len() + 1;
    steps.push(node(e, measure, Operation::Read, &all, 0.0));
    steps.push(node(e, measure + 1, Operation::Wait, &all, 0.0));
    tokenize(e, &mut steps, &edges(p));
    Ok(steps)
}

/// Local dep lists over `[retrieve, ..declared.., measure, return]`, mirroring
/// the host's `dag::wrap`: declared deps reindexed by +1, a dep-less stage
/// attached to retrieve, measurement waiting on the leaves, the return on
/// measurement.
fn edges(p: &Protocol) -> Vec<Vec<usize>> {
    let mut deps = vec![Vec::new()];
    for s in &p.steps {
        let shifted = s.deps.iter().map(|&d| d + 1).collect();
        deps.push(if s.deps.is_empty() { vec![0] } else { shifted });
    }
    let measure = deps.len();
    deps.push(leaves(&deps));
    deps.push(vec![measure]);
    deps
}

/// Steps nothing depends on. Measurement waits for these rather than for every
/// stage: equivalent in time, but only this keeps the edge set readable.
fn leaves(deps: &[Vec<usize>]) -> Vec<usize> {
    (0..deps.len())
        .filter(|i| !deps.iter().any(|d| d.contains(i)))
        .collect()
}

/// One token per edge, named for both endpoints and appended to both steps.
/// A producer-only name (`dep-<i>`) is wrong: two steps depending on the same
/// parent would share it, and inference pairs every overlap, so the siblings
/// would get a fabricated edge between them.
fn tokenize(e: usize, steps: &mut [StepDsl], deps: &[Vec<usize>]) {
    for (j, list) in deps.iter().enumerate() {
        for &i in list {
            let token = format!("e{e}-dep-{i}-{j}");
            steps[i].labware.push(token.clone());
            steps[j].labware.push(token);
        }
    }
}

/// `labware` starts EMPTY and only ever gains dep tokens. Real samples go to
/// `parameters`, which is opaque to inference — that is the whole point.
fn node(e: usize, local: usize, operation: Operation, samples: &[u16], duration: f64) -> StepDsl {
    let mut parameters = HashMap::new();
    parameters.insert("samples".to_string(), serde_json::json!(samples));
    if duration > 0.0 {
        parameters.insert("duration_min".to_string(), serde_json::json!(duration));
    }
    StepDsl::new(format!("e{e}-s{local}"), operation, Vec::new(), parameters)
}

/// Every sample, for the three stages the host applies to the whole experiment.
fn fan(samples: usize) -> Vec<u16> {
    (0..samples.max(1) as u16).collect()
}

/// A file is a trust boundary, and one check here is load-bearing beyond taste:
/// net infers edge DIRECTION from definition order, so a forward dep would come
/// back reversed instead of rejected — silently the wrong graph.
fn validate(p: &Protocol) -> Result<(), String> {
    if p.samples < 1 {
        return Err("samples must be at least 1".to_string());
    }
    if p.steps.is_empty() {
        return Err("declares no steps".to_string());
    }
    for (i, s) in p.steps.iter().enumerate() {
        if let Some(&bad) = s.deps.iter().find(|&&d| d >= i) {
            return Err(format!("step {i} depends on step {bad}, which is not earlier than it"));
        }
        if s.duration < 0.0 {
            return Err(format!("step {i} duration {} is negative", s.duration));
        }
    }
    Ok(())
}

/// Host node kind → net operation, delegated to `lab.rs`'s single table.
///
/// This file used to hold a second copy of that map. It must not again: a device
/// advertising one op set while a step requests another does NOT hang, it completes
/// on the wrong instrument class with only the numbers wrong — the silent failure
/// the ledger's "put it in ONE table" exists to prevent. The step→op direction and
/// the device→op-set direction read the same rows; only `lab.rs` owns them.
///
/// (`storage` and `trash` resolve to `Wait` there because none of the 11 ops is
/// labware MOTION: nothing is done to the plate, time just passes.)
fn operation(kind: &str) -> Result<Operation, String> {
    crate::lab::operation_for(kind)
}

// Out-of-line so `workflow.rs` stays inside the file limit, and named for its
// parent because `src/` has no per-module test subdirectories.
#[cfg(test)]
#[path = "workflowtests.rs"]
mod workflowtests;
