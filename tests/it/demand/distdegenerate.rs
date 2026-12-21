//! Assigning ANY distribution variant to a timing parameter must leave every
//! reported metric finite.
//!
//! The web panel lets you swap a processing time from a constant to any of the 7
//! `DistributionParams` variants. Doing that killed the sim viewer with
//! `Cannot read properties of null (reading 'toFixed')`, and the chain ran all the
//! way down into the engine: the panel seeded the new variant's fields with 0, so
//! exponential arrived as `lambda: 0`; `rand_distr::Exp::new(0.0)` returns Ok and
//! samples `+inf` (it does NOT error, so `unwrap_or` never fired); durations went
//! infinite; the aggregate metrics computed `0/0 = NaN`; `serde_json` writes NaN
//! and inf as JSON `null`; and the readout died formatting null.
//!
//! `finite_or_zero` in `crates/model/src/distributions.rs` is the guard, applied at both
//! choke points (`sampling::sample_from_params`, `moments::mean_from_params`).
//! The degenerate cases below are the exact ones that reproduced the crash.

use simlab::distributions::TimingDistribution;
use simlab::{demand, engine, graph, parameters};

const SEED: u64 = 42;

/// Every variant the web panel offers, in the on-the-wire shape it sends.
fn healthy_variants() -> Vec<(&'static str, &'static str)> {
    vec![
        ("constant", r#"{"type":"constant","params":{"value":20.0}}"#),
        ("normal", r#"{"type":"normal","params":{"mean":20.0,"std_dev":5.0}}"#),
        ("lognormal", r#"{"type":"lognormal","params":{"mu":2.95,"sigma":0.3}}"#),
        ("beta", r#"{"type":"beta","params":{"alpha":2.0,"beta":2.0,"min":10.0,"max":30.0}}"#),
        ("uniform", r#"{"type":"uniform","params":{"min":10.0,"max":30.0}}"#),
        ("exponential", r#"{"type":"exponential","params":{"lambda":0.05}}"#),
        ("gamma", r#"{"type":"gamma","params":{"shape":2.0,"scale":10.0}}"#),
    ]
}

/// Parameter sets whose closed-form mean or sampled draw is non-finite:
/// `1/0`, `0*0` at zero scale, `0/(0+0)`, and a range that is a single point.
fn degenerate_variants() -> Vec<(&'static str, &'static str)> {
    vec![
        ("exponential lambda=0", r#"{"type":"exponential","params":{"lambda":0.0}}"#),
        ("gamma shape=0", r#"{"type":"gamma","params":{"shape":0.0,"scale":0.0}}"#),
        (
            "beta alpha=beta=0",
            r#"{"type":"beta","params":{"alpha":0.0,"beta":0.0,"min":0.0,"max":0.0}}"#,
        ),
        ("normal std_dev=0", r#"{"type":"normal","params":{"mean":0.0,"std_dev":0.0}}"#),
        ("uniform min=max", r#"{"type":"uniform","params":{"min":0.0,"max":0.0}}"#),
        ("lognormal sigma=0", r#"{"type":"lognormal","params":{"mu":0.0,"sigma":0.0}}"#),
        ("constant value=0", r#"{"type":"constant","params":{"value":0.0}}"#),
    ]
}

/// Small but contended: enough load that the metrics have real denominators,
/// small enough that 14 runs stay fast.
fn params_with(field: Field, json: &str) -> parameters::Parameters {
    let dist = serde_json::from_str(json).unwrap_or_else(|e| panic!("{json}: {e}"));
    let mut params = parameters::Parameters {
        bpa_num: 4,
        ipb_num: 6,
        total_experiments: 200,
        ..Default::default()
    };
    *(field.1)(&mut params) = dist;
    params
}

/// A timing field by name, and the way to reach it: a table rather than a match, one row a field.
type Field = (&'static str, fn(&mut parameters::Parameters) -> &mut TimingDistribution);

const STORAGE: Field = ("storage_time", |p| &mut p.storage_time);
const FIELDS: [Field; 5] = [
    STORAGE,
    ("single_short_time", |p| &mut p.single_short_time),
    ("single_long_time", |p| &mut p.single_long_time),
    ("multi_short_time", |p| &mut p.multi_short_time),
    ("multi_long_time", |p| &mut p.multi_long_time),
];

fn run(params: &parameters::Parameters) -> engine::Results {
    let g = graph::Graph::build(params);
    let events = demand::generate(params, SEED);
    let scheduler = simlab::scheduler::from_name(&params.scheduler_type);
    engine::run(&g, params, &events, SEED, &*scheduler)
}

/// Exactly the fields the web readout formats, plus the rest of the scalar
/// surface: any one of them arriving as NaN or inf becomes JSON `null`.
fn finite_metrics(r: &engine::Results) -> Vec<(&'static str, f64)> {
    vec![
        ("avg_time", r.avg_time),
        ("avg_idle_time", r.avg_idle_time),
        ("avg_backlog_time", r.avg_backlog_time),
        ("execution_efficiency", r.execution_efficiency),
        ("facility_utilization", r.facility_utilization),
        ("system_efficiency", r.system_efficiency),
        ("avg_complexity", r.avg_complexity),
        ("sim_span", r.sim_span),
    ]
}

fn assert_all_finite(label: &str, r: &engine::Results) {
    for (name, value) in finite_metrics(r) {
        assert!(value.is_finite(), "{label}: {name} is {value}, not finite");
    }
}

#[test]
fn every_variant_on_every_timing_field_reports_finite_metrics() {
    for (name, json) in healthy_variants() {
        for field in FIELDS {
            let results = run(&params_with(field, json));
            assert_all_finite(&format!("{name} on {}", field.0), &results);
        }
    }
}

#[test]
fn degenerate_parameters_report_finite_metrics_instead_of_nan() {
    for (name, json) in degenerate_variants() {
        let results = run(&params_with(STORAGE, json));
        assert_all_finite(name, &results);
    }
}

/// Serialization is the last hop before the browser. A finite metric survives the
/// round trip as a number; a NaN would come back as `null` and reintroduce the
/// exact `null.toFixed()` crash.
#[test]
fn degenerate_runs_serialize_without_a_null_metric() {
    for (name, json) in degenerate_variants() {
        let results = run(&params_with(STORAGE, json));
        let wire = serde_json::to_value(&results).unwrap();
        for (metric, _) in finite_metrics(&results) {
            assert!(!wire[metric].is_null(), "{name}: {metric} serialized as null");
        }
    }
}
