//! The params-JSON contract: defaults, what a file may omit, what round-trips, and
//! what `from_file` / `validate` refuse. (Facility sizes live in `facility/tests.rs`.)

use super::*;

/// Write `json` to a per-test temp file, load it, and clean up.
fn load(name: &str, json: &str) -> Result<Parameters, String> {
    let path = std::env::temp_dir().join(format!("simlab_test_{name}_{}.json", std::process::id()));
    std::fs::write(&path, json).unwrap();
    let result = Parameters::from_file(&path);
    let _ = std::fs::remove_file(&path);
    result
}

/// Defaults are a valid facility whose ratios sum to 1, with the demand primitives in
/// range, the window at a week, and `burst_size` (deprecated) inert at 0 with no hint.
#[test]
fn default_parameters_are_valid() {
    let p = Parameters::default();
    assert!(p.b2b_time > 0.0 && (0.0..=1.0).contains(&p.fail_rate) && p.bpa_num > 0 && p.ipb_num > 0);
    assert!((p.node_type_ratios.iter().sum::<f64>() - 1.0).abs() < 0.001);
    assert!(p.total_experiments > 0 && (0.0..=1.0).contains(&p.cyclicality) && (0.0..24.0).contains(&p.peak_hour));
    assert_eq!((p.sim_duration, p.duration()), (None, SIM_DURATION_MINUTES));
    assert_eq!((p.burst_size, p.deprecations().len()), (0, 0));
    assert_eq!(p.total_experiments, default_total_experiments());
}

/// The template a user edits parses back to what wrote it, including the demand curve, which is
/// configured only from parameter files, so a dropped field silently disables it.
#[test]
fn the_template_json_round_trips() {
    let p = Parameters { cyclicality: 0.5, peak_hour: 9.0, ..Parameters::default() };
    let json = p.to_template_json();
    for field in ["total_experiments", "cyclicality", "peak_hour"] {
        assert!(json.contains(field), "template missing {field}");
    }
    let parsed: Parameters = serde_json::from_str(&json).unwrap();
    assert_eq!((parsed.bpa_num, parsed.ipb_num, parsed.dist_balance), (p.bpa_num, p.ipb_num, p.dist_balance));
    assert_eq!((parsed.total_experiments, parsed.cyclicality, parsed.peak_hour), (p.total_experiments, p.cyclicality, p.peak_hour));
}

/// A config predating the curve fields loads with their defaults.
#[test]
fn partial_json_defaults_missing_fields() {
    let parsed: Parameters = serde_json::from_str(r#"{"bpa_num": 5}"#).unwrap();
    assert_eq!(parsed.bpa_num, 5);
    assert_eq!((parsed.cyclicality, parsed.peak_hour), (default_cyclicality(), default_peak_hour()));
    assert_eq!(parsed.total_experiments, default_total_experiments());
}

/// Legacy `burst_size` still loads, changes nothing about N, and warns by name.
#[test]
fn legacy_burst_size_json_still_loads_and_warns() {
    let parsed: Parameters = serde_json::from_str(r#"{"burst_size": 16}"#).unwrap();
    assert_eq!((parsed.burst_size, parsed.total_experiments), (16, default_total_experiments()));
    let warnings = parsed.deprecations();
    assert_eq!(warnings.len(), 1, "non-zero burst_size warns once");
    let msg = &warnings[0];
    assert!(msg.contains("deprecated") && msg.contains("total_experiments"));
}

/// Legacy `service_min`/`service_max` and `step_weight_min`/`step_weight_max` still load, are
/// ignored, and warn by name; the defaults (a range of nothing) stay silent.
#[test]
fn legacy_label_ranges_still_load_and_warn() {
    let old: Parameters = serde_json::from_str(r#"{"service_min": 5, "service_max": 90, "step_weight_min": 2, "step_weight_max": 20}"#).unwrap();
    let warnings = old.deprecations();
    assert!(warnings.iter().any(|w| w.contains("service_min") && w.contains("deprecated")), "a service range warns");
    assert!(warnings.iter().any(|w| w.contains("step_weight_min") && w.contains("deprecated")), "a step-weight range warns");
    assert!(Parameters::default().deprecations().is_empty());
}

#[test]
fn distribution_format() {
    let json = r#"{
        "single_short_time": {"type": "constant", "params": {"value": 5.0}},
        "single_long_time": {"type": "normal", "params": {"mean": 30.0, "std_dev": 2.0}},
        "multi_short_time": {"type": "uniform", "params": {"min": 10.0, "max": 20.0}},
        "multi_long_time": {"type": "gamma", "params": {"shape": 3.0, "scale": 15.0}}
    }"#;
    let params: Parameters = serde_json::from_str(json).unwrap();
    assert_eq!(params.single_short_time.mean(), 5.0);
    assert_eq!(params.single_long_time.mean(), 30.0);
    assert_eq!(params.multi_short_time.mean(), 15.0);
    assert_eq!(params.multi_long_time.mean(), 45.0);
}

/// `mean_rate()` = N/T is derived, not an input; a zero window is 0, not a NaN.
#[test]
fn mean_rate_is_experiments_over_duration() {
    let p = Parameters { total_experiments: 1440, sim_duration: Some(1440.0), ..Parameters::default() };
    assert!((p.mean_rate() - 1.0).abs() < 1e-9);
    assert_eq!(Parameters { sim_duration: Some(2880.0), ..Parameters::default() }.duration(), 2880.0);
    assert_eq!(Parameters { sim_duration: Some(0.0), ..Parameters::default() }.mean_rate(), 0.0);
}

#[test]
fn a_missing_file_or_ratios_not_summing_to_one_are_refused() {
    assert!(Parameters::from_file(&std::env::temp_dir().join("does_not_exist_simlab.json")).is_err());
    let err = load("ratios", r#"{"node_type_ratios": [0.5, 0.3, 0.1, 0.1, 0.1]}"#).unwrap_err();
    assert!(err.contains("must sum to 1.0"), "{err}");
}

/// S-118, the exact repro: `bpa_num 2, ipb_num 2` built a facility of four TRASH CANS and
/// every scheduler panicked with `no nodes of traits`. Two slots cannot hold the five
/// instrument types the default ratios ask for, so the file is refused BY NAME — while
/// zeroing a ratio is how a small facility stays legal (four types, four slots).
#[test]
fn a_bench_with_fewer_slots_than_instrument_types_is_refused_naming_ipb_num() {
    let err = load("trash", r#"{"bpa_num":2,"ipb_num":2,"total_experiments":5,"sim_duration":50.0}"#)
        .expect_err("a lab of bins is not a smaller lab");
    assert!(err.contains("ipb_num") && err.contains('5'), "{err}");
    let four = load("four", r#"{"bpa_num":2,"ipb_num":4,"node_type_ratios":[0.25,0.25,0.25,0.25,0.0]}"#);
    assert!(four.is_ok(), "{:?}", four.err());
}

/// S-166: the guard is on the VALUE, so the two doors cannot disagree. A file and a wire
/// request carrying the same facility are refused with the same sentence.
#[test]
fn the_wire_and_the_file_refuse_an_impossible_facility_identically() {
    let from_file = load("s166", r#"{"bpa_num":5,"ipb_num":4}"#).expect_err("the CLI refuses 5x4");
    let from_value = Parameters { bpa_num: 5, ipb_num: 4, ..Default::default() }.validate().expect_err("and so must the value");
    assert_eq!(from_value, from_file, "one door refuses in words the other does not");
    assert!(from_file.contains("ipb_num = 4"), "{from_file}");
}

/// A share floor of 0 draws shares of 0 tickets, which a saved file's own loader refuses; the
/// floor is refused by name instead, on the value, so every door says the same.
#[test]
fn a_ticket_floor_of_zero_is_refused_by_name() {
    let err = Parameters { ticket_min: 0, ticket_max: 9, ..Default::default() }.validate().expect_err("no share of 0");
    assert!(err.contains("ticket_min = 0"), "{err}");
    assert!(load("t0", r#"{"ticket_min": 0}"#).unwrap_err().contains("ticket_min"));
}

/// A class mix a step could not be drawn from is refused by name: a NaN or negative weight
/// would silently pick one class, and an all-zero mix names none.
#[test]
fn a_class_mix_that_cannot_be_drawn_from_is_refused_by_name() {
    for bad in [[f64::NAN, 1.0, 1.0, 0.0], [1.0, -0.5, 1.0, 0.0], [1.0, 1.0, f64::INFINITY, 0.0], [1.0, 1.0, 1.0, -1.0]] {
        let err = Parameters { class_mix: bad, ..Default::default() }.validate().expect_err("unusable weight");
        assert!(err.contains("class_mix weight"), "{err}");
    }
    let err = Parameters { class_mix: [0.0; 4], ..Default::default() }.validate().expect_err("all zero");
    assert!(err.contains("class_mix is all zero"), "{err}");
    assert!(Parameters { class_mix: [0.0, 2.0, 0.0, 0.0], ..Default::default() }.validate().is_ok());
    assert_eq!(load("mix", r#"{"class_mix": [1, 2, 3]}"#).unwrap().class_mix, [1.0, 2.0, 3.0, 0.0]);
}

/// Single/Short is the mix's fourth weight: a file may give it, a file of three reads it as 0, and
/// a mix that leaves it at 0 is written as the three it was read from, so an older file round-trips
/// byte for byte. Two or five weights are refused by name.
#[test]
fn class_mix_takes_a_fourth_weight_for_single_short_and_writes_three_without_it() {
    assert_eq!(load("mix4", r#"{"class_mix": [1, 2, 3, 4]}"#).unwrap().class_mix, [1.0, 2.0, 3.0, 4.0]);
    let three = serde_json::to_value(Parameters::default()).unwrap();
    assert_eq!(three["class_mix"], serde_json::json!([1.0, 1.0, 1.0]));
    let four = serde_json::to_value(Parameters { class_mix: [1.0, 0.0, 0.0, 2.0], ..Default::default() }).unwrap();
    assert_eq!(four["class_mix"], serde_json::json!([1.0, 0.0, 0.0, 2.0]));
    for bad in [r#"{"class_mix": [1, 2]}"#, r#"{"class_mix": [1, 2, 3, 4, 5]}"#] {
        assert!(load("bad", bad).unwrap_err().to_string().contains("class_mix has"), "{bad}");
    }
}

/// Issue #62: every field that sizes a run has a ceiling, refused by name. Each was accepted
/// before the fix, and a run of it allocated until the process aborted.
#[test]
fn every_field_that_sizes_a_run_is_refused_past_its_ceiling() {
    let d = Parameters::default;
    let cases = [
        ("total_experiments", Parameters { total_experiments: MOST_EXPERIMENTS + 1, ..d() }),
        ("bpa_num * ipb_num", Parameters { bpa_num: 100, ipb_num: 100, ..d() }),
        ("samples_max", Parameters { samples_max: MOST_PLATES + 1, ..d() }),
        ("steps_max", Parameters { steps_max: MOST_STEPS + 1, ..d() }),
        ("storage_capacity", Parameters { storage_capacity: MOST_SLOTS + 1, ..d() }),
        ("sim_duration", Parameters { sim_duration: Some(MOST_MINUTES * 2.0), ..d() }),
        ("sim_duration", Parameters { sim_duration: Some(f64::NAN), ..d() }),
        ("periodic arrivals", Parameters { periodic_experiments: 10, periodic_period: 1e-6, ..d() }),
        ("samples_max x steps_max", Parameters { total_experiments: 100_000, samples_max: 100, steps_max: 100, ..d() }),
    ];
    for (name, p) in cases {
        let e = p.validate().expect_err(name);
        assert!(e.contains(name) && e.contains("most"), "{name}: {e}");
    }
}

/// `bpa_num * ipb_num` is computed without wrapping: a product past `usize::MAX` that wraps to a
/// small figure is still refused by name.
#[test]
fn a_layout_whose_product_wraps_is_refused() {
    let p = Parameters { bpa_num: usize::MAX / 2 + 1, ipb_num: 6, ..Default::default() };
    assert!(p.validate().unwrap_err().contains("bpa_num * ipb_num"));
}

/// The ceilings sit above what the page computes in the browser and the profiling workload.
#[test]
fn the_ceilings_admit_the_largest_runs_in_use() {
    let heavy = Parameters { bpa_num: 12, ipb_num: 18, samples_max: 16, steps_max: 10, total_experiments: 25_000, ..Default::default() };
    assert_eq!(heavy.validate(), Ok(()));
}

/// Single/Short is the instrument mix's sixth share: a file may give it, a file of five reads it
/// as 0, and shares that leave it at 0 are written as the five they were read from, so an older
/// file round-trips byte for byte. Four or seven shares are refused by name.
#[test]
fn node_type_ratios_take_a_sixth_share_for_single_short_and_write_five_without_it() {
    let five = load("r5", r#"{"node_type_ratios": [0.3, 0.3, 0.1, 0.3, 0.0]}"#).unwrap();
    assert_eq!(five.node_type_ratios, [0.3, 0.3, 0.1, 0.3, 0.0, 0.0]);
    let six = load("r6", r#"{"node_type_ratios": [0.3, 0.2, 0.1, 0.2, 0.1, 0.1]}"#).unwrap();
    assert_eq!(six.node_type_ratios[SINGLE_SHORT_SHARE], 0.1);
    assert_eq!(serde_json::to_value(&six).unwrap()["node_type_ratios"], serde_json::json!([0.3, 0.2, 0.1, 0.2, 0.1, 0.1]));
    assert_eq!(serde_json::to_value(Parameters::default()).unwrap()["node_type_ratios"], serde_json::json!([0.2, 0.2, 0.2, 0.2, 0.2]));
    for bad in [r#"{"node_type_ratios": [0.25, 0.25, 0.25, 0.25]}"#, r#"{"node_type_ratios": [0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.4]}"#] {
        assert!(load("badratios", bad).unwrap_err().contains("node_type_ratios has"), "{bad}");
    }
}

/// Storage and Single/Short have a time each: a reader is timed without re-timing storage. A file
/// that predates `storage_time` times storage by its `single_short_time`, the bin the two shared,
/// so it runs as before; the value is copied, so Single/Short's time moves alone afterwards.
#[test]
fn storage_has_its_own_time_and_an_older_file_times_it_by_single_short() {
    use crate::graph::{SINGLE_SHORT_TRAITS, STORAGE_TRAITS};
    let both = load("st2", r#"{"storage_time": 2.0, "single_short_time": 9.0}"#).unwrap();
    assert_eq!((STORAGE_TRAITS.processing_time(&both), SINGLE_SHORT_TRAITS.processing_time(&both)), (2.0, 9.0));
    let mut old = load("st1", r#"{"single_short_time": 7.0}"#).unwrap();
    assert_eq!((old.storage_time.mean(), old.single_short_time.mean()), (7.0, 7.0));
    old.single_short_time = crate::distributions::TimingDistribution::constant(1.0);
    assert_eq!(STORAGE_TRAITS.processing_time(&old), 7.0);
    let d = Parameters::default();
    assert_eq!((d.storage_time.mean(), load("st0", "{}").unwrap().storage_time.mean()), (DEFAULT_STORAGE_TIME, DEFAULT_SINGLE_SHORT_TIME));
    let again: Parameters = serde_json::from_value(serde_json::to_value(&both).unwrap()).unwrap();
    assert_eq!((again.storage_time.mean(), again.single_short_time.mean()), (2.0, 9.0), "written and read back");
}
