//! Submitted experiment graphs: the wire format, its validation, and the
//! `DemandEvent`s it becomes. A submitted file IS the demand — `--experiments`
//! replaces `total_experiments` and the complexity draws, and every stream is
//! skipped, because a stream would overwrite a declared deadline. Separate from
//! `dag::DagStep` on purpose: `NodeTraits` serializes as a structural detail
//! nobody should hand-author, so `kind` is a friendly name, mapped here. All
//! three derive BOTH directions (B-28) — the input format is also the output
//! format the fidelity bridge hands back. Validation is not optional: this is a
//! file, i.e. a trust boundary, and the executor's `deps` walk assumes
//! backwards-pointing edges (so does `depth`, and so does `wrap`'s +1 reindex).

use crate::demand::DemandEvent;
use crate::parameters::Parameters;
use std::sync::Arc;

mod counts;
pub mod export;
mod format;
mod kinds;
mod repeat;
mod spawn;
pub use format::{Protocol, Step};
pub use repeat::Repeat;
mod scenario;
pub use kinds::{class_label, device_kind, kind_from_name};
pub use scenario::{Described, describe, scenario};

/// One submitted file: any number of experiment graphs.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Submission {
    pub experiments: Vec<Protocol>,
}

/// Real milliseconds per simulated minute when a run leaves this process. Lives here
/// rather than in `cli::args` (which re-exports it) because `cli` is `main.rs`'s child,
/// not the library's: the HTTP route needs the same default and cannot see it there.
pub const DEFAULT_TIME_FACTOR: f64 = 1.0;
/// Wall-clock seconds a cloud run may take before N is auto-clamped. **0 = unbounded**, and
/// that is the default: the budget became enforceable at S-114, and until then this was 60,
/// a number nothing could act on. A 60s deadline applied to what the flag now really does
/// clamps a MEASURED 40-experiment run on a 10-device fleet to 7 — for every cloud run, from
/// both front ends, without anyone asking. So the deadline is opt-in and this is the off value.
pub const DEFAULT_TIME_BUDGET_SECS: u64 = 0;
/// Real milliseconds a device waits between asking the queue for work. Matches net's
/// own `DEFAULT_POLL_INTERVAL_MS`, so a fleet brought up without it polls the same way
/// — but the host now SETS it (S-119), because divided by `time_factor` it is idle time
/// the walk pays per operation and nobody could see where it came from. Since S-184 the
/// host DERIVES it (`fidelity::polling`) and this is the ceiling of that derivation: a
/// fleet is never made to poll slower than it used to.
pub const DEFAULT_POLL_INTERVAL_MS: u64 = 1000;
/// The floor of the same derivation, and a REQUEST-RATE bound rather than a modelling one:
/// every device polls this often, so 10 devices at 50 ms is 200 requests a second.
pub const MIN_POLL_INTERVAL_MS: u64 = 50;
/// Where an ALREADY-DEPLOYED fleet's task queue listens, e.g. `http://127.0.0.1:8000`.
/// Set means this run addresses somebody else's fleet; unset means it brings up its own.
///
/// Here rather than in `fidelity::queue` (which re-exports it) since S-122: that module is
/// `#[cfg(feature = "cloud")]`, and the warning that a facility's `fail_rate` cannot reach
/// an addressed fleet's devices has to print from a DEFAULT build, which has no `queue`.
pub const QUEUE_ENV: &str = "SIMLAB_QUEUE";

/// Where a RUNNING host looks for a policy change (S-157): a file holding one scheduler name.
/// Absent — which is every run that never asks for one — means the deployed policy ranks the
/// whole run, as it always did.
///
/// `target/hostrun` is where the compose fleet's `simlab-host` had its bind mount. The
/// Kubernetes Job that replaced it mounts nothing from the laptop, so a DETACHED run does not
/// see a switch written here: it watches `/tmp/policy` inside its pod (via [`POLICY_ENV`]).
pub const DEFAULT_POLICY_FILE: &str = "target/hostrun/policy";

/// Overrides [`DEFAULT_POLICY_FILE`]; the `simlab-host` Job sets it to `/tmp/policy`.
pub const POLICY_ENV: &str = "SIMLAB_POLICY_FILE";

/// How often a run re-reads the policy file. Short against a fleet operation (tens of
/// milliseconds at a realistic `--time-factor`), so a switch takes effect at the next drained
/// barrier rather than at the next poll.
pub const POLICY_POLL_MS: u64 = 100;

/// Exactly what the fidelity bridge needs from `Parameters` — never `Parameters`
/// itself, which would publish ~40 host fields as a wire contract the far side's
/// `deny_unknown_fields` then breaks on for every future host parameter. The two
/// clocks ride along: the bridge cannot turn host durations into real sleeps
/// without `time_factor` (real ms per simulated minute), nor clamp N without
/// `time_budget_secs`. `sim_duration` is RESOLVED, never the raw `Option`.
/// `node_type_ratios` is positional and load-bearing — see `fidelity::spec`, which fills it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacilitySpec {
    pub bpa_num: usize, pub ipb_num: usize, pub dist_balance: f64,
    pub storage_capacity: usize, pub fail_rate: f64, pub downtime: f64,
    pub sim_duration: f64, pub seed: u64, pub time_factor: f64,
    pub time_budget_secs: u64,
    /// The instrument mix in its own wire form (`parameters::ratios`): five shares, or six with
    /// Single/Short's, so a facility.json that gives Single/Short none is the one it was.
    #[serde(with = "crate::parameters::ratios")]
    pub node_type_ratios: [f64; 6],
    /// The step mix (`Parameters::class_mix`), in its own wire form (3 weights or 4), so the
    /// bridge draws a synthesized round's class by the host's weights (#135). `default` so an
    /// older facility.json still loads, with the default mix.
    #[serde(default = "crate::parameters::defaults::default_class_mix", with = "crate::parameters::mix")]
    pub class_mix: [f64; 4],
    /// Real milliseconds between a device's polls for work. `default` so an older
    /// facility.json still loads against `deny_unknown_fields`' stricter sibling — a
    /// missing field here means the fleet's own 1000 ms, which is what it did before.
    #[serde(default = "poll_interval_default")]
    pub poll_interval_ms: u64,
    /// The scheduling policy this deployment was built with (S-104a), by the name
    /// `scheduler::from_name` dispatches on. On the wire because a fleet that cannot say
    /// which policy produced it is not an artifact, it is a side effect: nothing about a
    /// staged or brought-up fleet recorded the scheduler before this field existed.
    /// `default` for the same reason `poll_interval_ms` has one: an older facility.json still
    /// loads. It loads with the default rule, fcfs; before rebuild slice 1 that default was
    /// `greedy` (now `random`), so an old file without the field deploys fcfs, not greedy.
    #[serde(default = "scheduler_default")]
    pub scheduler: String,
}

/// The same default `Parameters` itself carries, so a missing field and an unset flag
/// deploy the same policy.
fn scheduler_default() -> String {
    crate::parameters::defaults::default_scheduler_type()
}

fn poll_interval_default() -> u64 {
    DEFAULT_POLL_INTERVAL_MS
}

/// Read and validate a submitted file. `Err` is a message fit to print.
pub fn load(path: &std::path::Path, params: &Parameters, graph: &crate::graph::Graph, seed: u64) -> Result<Vec<DemandEvent>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    scenario::events_for(&text, params, graph, seed)
}

/// The whole conversion, split from `load` so tests need no temp file.
pub fn from_json(text: &str, params: &Parameters, seed: u64) -> Result<Vec<DemandEvent>, String> {
    from_submission(parse(text)?, params, seed)
}

/// The file as its wire type, refused when it is not one or declares nothing. Split from
/// [`from_submission`] so a caller can check the declaration against a facility first
/// (`scenario`), while the indices in its messages are still the file's own.
pub fn parse(text: &str) -> Result<Submission, String> {
    if text.trim_start().starts_with('[') {
        return Err(r#"experiments file: a bare list; the file is an object, { "experiments": [ ... ] }"#.to_string());
    }
    let sub: Submission = serde_json::from_str(text).map_err(|e| format!("experiments file: {e}"))?;
    if sub.experiments.is_empty() {
        return Err("experiments file declares no experiments".to_string());
    }
    Ok(sub)
}

/// Validate and convert, in file order, refuse the file if the rule in `params` ranks on a
/// label it lacks (checked while the ids are still the file's own indices), expand the counted
/// entries (`counts`; `seed` draws their arrivals and nothing else), then sort by arrival
/// (`demand::finalize`).
pub fn from_submission(sub: Submission, params: &Parameters, seed: u64) -> Result<Vec<DemandEvent>, String> {
    validate::tasks(&sub.experiments)?;
    counts::total(&sub.experiments)?;
    let (mut entries, mut derived) = (Vec::with_capacity(sub.experiments.len()), Vec::new());
    for (i, p) in sub.experiments.into_iter().enumerate() {
        let (count, due_in) = (p.count, p.due_in);
        let (event, children) = event(i, p, params).map_err(|e| format!("experiment {i}: {e}"))?;
        if count.is_some() && !children.is_empty() {
            return Err(format!("experiment {i}: a counted entry may not spawn work; list its copies"));
        }
        derived.extend(children);
        entries.push(counts::Template { event, count, due_in });
    }
    {
        // Scoped: a clone of a derived event shares its plan, which `spawn::finalize` renumbers.
        let declared: Vec<DemandEvent> = entries.iter().map(|t| t.event.clone()).chain(derived.iter().cloned()).collect();
        crate::inputs::check(&params.scheduler_type, &declared)?;
    }
    let mut events = counts::expand(entries, params, seed);
    events.extend(derived);
    spawn::finalize(&mut events);
    Ok(events)
}

/// One protocol to one event, and the derived events its steps spawn (`spawn.rs`). No stream
/// runs: every label is the file's, and a missing one stays `None`.
fn event(id: usize, mut p: Protocol, params: &Parameters) -> Result<(DemandEvent, Vec<DemandEvent>), String> {
    validate::protocol(&p)?;
    counts::check(&p)?;
    let deadline = counts::due(&p, p.submit_time);
    let entry = counts::entry(id, &p);
    let steps = p.steps.len();
    let mut declared = Vec::with_capacity(steps);
    let mut expanded = repeat::expand(std::mem::take(&mut p.steps), p.repeat)?;
    let children = spawn::children(id, p.submit_time, &mut expanded, params)?;
    for (i, s) in expanded.into_iter().enumerate() {
        declared.push(validate::declare(s).map_err(|e| format!("step {i}: {e}"))?);
    }
    let dag = plan(declared, &mut p, params);
    let event = DemandEvent {
        time: p.submit_time, experiment_id: id, samples: p.samples, steps,
        priority: p.priority, deadline, period: p.period,
        tickets: p.tickets.map(|t| t as usize), class: p.class, task: p.task, from_file: true, entry,
        dag: Some(Arc::new(dag)),
    };
    Ok((event, children))
}

/// The DAG of `declared` steps with `p`'s measurement, plate fields and zone, taken out of `p`.
fn plan(declared: Vec<crate::paths::DagStep>, p: &mut Protocol, params: &Parameters) -> crate::paths::ExperimentDag {
    let mut dag = crate::paths::dag::wrap(p.samples, declared, params);
    let m = dag.steps.len() - 2;
    dag.steps[m].duration = p.measure_min.unwrap_or(0.0);
    dag.steps[m].instrument_type = p.measure_type.take();
    dag.steps[m].kind = measure_class(p);
    (dag.measure, dag.trash, dag.retrieve, dag.returns) = (p.measure.take(), p.trash.take().unwrap_or_default(), p.retrieve_min.take(), p.return_min.take());
    dag.zone = p.zone.take();
    dag
}

/// The class an entry's measurement runs on: its `measure_kind`, else Single/Long.
pub(crate) fn measure_class(p: &Protocol) -> crate::graph::NodeTraits {
    p.measure_kind.as_deref().and_then(|k| kind_from_name(k).ok()).unwrap_or(crate::graph::MEASUREMENT_TRAITS)
}

mod validate;

#[cfg(test)]
mod tests;
