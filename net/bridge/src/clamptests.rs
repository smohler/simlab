use super::*;
use serde_json::json;
use shared::models::operation::Operation;

/// A chain of `n` steps, each `min` simulated minutes, linked by per-edge labware
/// tokens in `workflow.rs`'s format so `infer_dependencies` sees the same shape the
/// real translation produces. Chained on purpose: the critical path is then the whole
/// sum, which makes the expected number arithmetic rather than a guess.
fn chain(n: usize, min: f64) -> WorkflowDsl {
    let steps = (0..n)
        .map(|i| {
            let mut labware = Vec::new();
            if i > 0 {
                labware.push(format!("e0-dep-{}-{i}", i - 1));
            }
            if i + 1 < n {
                labware.push(format!("e0-dep-{i}-{}", i + 1));
            }
            step(i, min, labware)
        })
        .collect();
    WorkflowDsl::new("t".into(), steps)
}

fn step(i: usize, min: f64, labware: Vec<String>) -> StepDsl {
    let mut parameters = HashMap::new();
    if min > 0.0 {
        parameters.insert(DURATION_KEY.to_string(), json!(min));
    }
    StepDsl { id: format!("e0-s{i}"), operation: Operation::Wait, labware, parameters }
}

#[test]
fn a_chain_costs_its_whole_length_and_parallel_steps_cost_one() {
    assert_eq!(critical_path_min(&chain(4, 10.0)), 40.0, "a chain sums");
    let loose = WorkflowDsl::new("t".into(), vec![step(0, 10.0, vec![]), step(1, 10.0, vec![])]);
    assert_eq!(critical_path_min(&loose), 10.0, "no shared labware means no edge, so no sum");
}

/// An absent `duration_min` means "however long that instrument takes" — charged as
/// zero rather than as an invented instrument time the bridge cannot know.
#[test]
fn an_absent_duration_is_charged_as_zero() {
    let dsl = WorkflowDsl::new("t".into(), vec![step(0, 0.0, vec![])]);
    assert_eq!(critical_path_min(&dsl), 0.0);
}

#[test]
fn a_run_inside_its_budget_is_not_clamped() {
    assert_eq!(clamp(900, 0.01, 60), Ok(900), "9s of work in a 60s budget");
    assert_eq!(clamp(900, 1.0, 900), Ok(900), "exactly on budget still fits");
}

/// The clamped count must itself FIT — a clamp that still blows the budget is worse
/// than no clamp, because it reports a number that reads as safe.
#[test]
fn an_over_budget_run_is_clamped_to_something_that_fits() {
    let run = clamp(900, 1.0, 100).expect("100 experiments is above the floor");
    assert!(run < 900, "must clamp");
    assert_eq!(run, 100);
    assert!(run as f64 * 1.0 <= 100.0, "the clamped count must fit the budget it was clamped to");
}

/// Below the floor the answer is an error, not a smaller number: a handful of
/// experiments satisfies any budget and measures nothing.
#[test]
fn a_budget_too_small_for_the_floor_errors_with_both_numbers() {
    let err = clamp(900, 100.0, 60).expect_err("the floor cannot be met");
    assert!(err.contains("1000"), "names the floor's estimate: {err}");
    assert!(err.contains("60"), "names the budget: {err}");
    assert_eq!(clamp(900, 6.0, 60), Ok(10), "exactly the floor is allowed, not an error");
}

/// Monotonicity is what makes the clamp explainable to an operator: paying for a
/// bigger budget must never buy fewer experiments.
#[test]
fn a_bigger_budget_never_yields_fewer_experiments() {
    let mut last = 0;
    for budget in [10u64, 25, 50, 100, 400, 900, 2000] {
        let run = clamp(900, 1.0, budget).unwrap_or(0);
        assert!(run >= last, "budget {budget} gave {run}, less than {last}");
        last = run;
    }
}

/// A free transport at `time_factor` 0 really is free, and must not divide by zero.
/// NaN takes the same path; infinity must NOT, because an infinite cost is not free.
#[test]
fn a_zero_cost_fits_and_an_infinite_one_does_not() {
    assert_eq!(clamp(900, 0.0, 1), Ok(900));
    assert_eq!(clamp(900, f64::NAN, 1), Ok(900));
    assert!(clamp(900, f64::INFINITY, 1).is_err(), "infinite cost is not free");
}

/// `time_factor` is real milliseconds per simulated minute, so the path term is
/// `minutes × factor / 1000` seconds. Doubling the factor doubles the estimate.
#[test]
fn the_estimate_scales_with_time_factor_and_charges_messages_per_experiment() {
    let dsl = chain(4, 10.0);
    let free = Duration::ZERO;
    assert_eq!(per_experiment_secs(&dsl, 1, 1000.0, free), 40.0, "40 min at 1000 ms/min");
    assert_eq!(per_experiment_secs(&dsl, 1, 2000.0, free), 80.0, "double the factor, double");
    let with_msgs = per_experiment_secs(&dsl, 1, 1000.0, Duration::from_millis(10));
    assert_eq!(with_msgs, 40.0 + 8.0 * 0.01, "4 steps x 2 messages x 10ms, all on one experiment");
}

/// The messages term is divided across experiments, so a bigger run costs LESS per
/// experiment — the DSL holds every experiment's steps at once.
#[test]
fn the_message_share_falls_as_the_run_grows() {
    let dsl = chain(4, 0.0);
    let one = per_experiment_secs(&dsl, 1, 1.0, Duration::from_millis(10));
    let many = per_experiment_secs(&dsl, 8, 1.0, Duration::from_millis(10));
    assert!(many < one, "{many} should be below {one}");
}

/// The warm-up probe is discarded because on `local` connection setup dwarfs the
/// steady-state per-message cost, which would inflate every estimate.
#[test]
fn the_measurement_discards_warm_up_and_refuses_too_few_probes() {
    assert!(measure_overhead(1, || Ok(())).is_err(), "one probe is all warm-up");
    let mut calls = 0;
    measure_overhead(4, || {
        calls += 1;
        Ok(())
    })
    .expect("four probes is enough");
    assert_eq!(calls, 4, "all four run; only the first is excluded from the mean");
}

#[test]
fn a_failing_probe_surfaces_rather_than_becoming_a_zero_overhead() {
    let err = measure_overhead(3, || Err("kernel refused".into())).expect_err("must not swallow");
    assert!(err.contains("kernel refused"), "keeps the transport's own words: {err}");
}

/// Equal counts mean no clamp, so there is nothing to say. The CLI and the web print
/// this same sentence from the same two numbers.
#[test]
fn the_note_appears_only_when_something_was_actually_clamped() {
    assert_eq!(note(900, 900), None);
    let text = note(900, 120).expect("a clamp has a note");
    assert!(text.contains("120") && text.contains("900"), "names both counts: {text}");
}
