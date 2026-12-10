use super::*;
use crate::parameters::Parameters;

fn result(name: &str, eff: f64) -> SchedulerResult {
    SchedulerResult {
        name: name.to_string(),
        throughput: 10,
        avg_time: 1.0,
        avg_idle_time: 1.0,
        avg_backlog_time: 1.0,
        execution_efficiency: eff,
        facility_utilization: 1.0,
        reroute_rate: 0.0,
        efficiency_distribution: None,
    }
}

/// One comparison round: `effs` is the efficiency each named scheduler scored.
fn round(effs: &[(&str, f64)]) -> SchedulerComparison {
    SchedulerComparison {
        parameters: Parameters::default(),
        seed: 7,
        total_events: 42,
        scheduler_results: effs.iter().map(|(n, e)| result(n, *e)).collect(),
    }
}

#[test]
fn the_highest_efficiency_scheduler_takes_the_win_for_that_round() {
    let wins = count_wins(&[round(&[("fcfs", 10.0), ("sjf", 90.0), ("edf", 50.0)])]);
    assert_eq!(wins.get("sjf"), Some(&1));
    assert_eq!(wins.get("fcfs"), None, "losers get no entry at all");
}

#[test]
fn wins_accumulate_across_rounds_and_sum_to_the_round_count() {
    let rounds = [
        round(&[("fcfs", 10.0), ("sjf", 90.0)]),
        round(&[("fcfs", 80.0), ("sjf", 20.0)]),
        round(&[("fcfs", 60.0), ("sjf", 30.0)]),
    ];
    let wins = count_wins(&rounds);
    assert_eq!((wins.get("fcfs"), wins.get("sjf")), (Some(&2), Some(&1)));
    assert_eq!(wins.values().sum::<usize>(), rounds.len());
}

#[test]
fn the_efficiency_range_reports_the_min_mean_and_max_over_the_rounds() {
    let rounds = [
        round(&[("sjf", 20.0)]),
        round(&[("sjf", 60.0)]),
        round(&[("sjf", 40.0)]),
    ];
    let (min, mean, max) = calculate_efficiency_range(&rounds, "sjf");
    assert_eq!((min, max), (20.0, 60.0), "sorted, not first/last seen");
    assert_eq!(mean, 40.0);
}

#[test]
fn a_single_round_collapses_the_range_onto_one_value() {
    let (min, mean, max) = calculate_efficiency_range(&[round(&[("edf", 55.5)])], "edf");
    assert_eq!((min, mean, max), (55.5, 55.5, 55.5));
}

#[test]
fn rounds_that_never_ran_the_named_scheduler_are_skipped() {
    let rounds = [round(&[("sjf", 20.0)]), round(&[("fcfs", 99.0)])];
    let (min, mean, max) = calculate_efficiency_range(&rounds, "sjf");
    assert_eq!((min, mean, max), (20.0, 20.0, 20.0), "fcfs's round is filtered");
}

#[test]
fn aggregating_keeps_the_base_seed_not_the_first_rounds_seed() {
    let rounds = [round(&[("fcfs", 10.0)]), round(&[("fcfs", 30.0)])];
    assert_eq!(rounds[0].seed, 7, "each round carries its own seed");
    assert_eq!(aggregate_comparisons(&rounds, 99).seed, 99);
}

#[test]
fn aggregating_keeps_one_row_per_scheduler_in_the_first_rounds_order() {
    let names = [("fcfs", 10.0), ("sjf", 20.0), ("edf", 30.0)];
    let out = aggregate_comparisons(&[round(&names), round(&names)], 1);
    let got: Vec<&str> = out.scheduler_results.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(got, ["fcfs", "sjf", "edf"]);
    assert_eq!(out.total_events, 42, "the event count carries over");
}
