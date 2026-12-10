use super::*;

fn result(name: &str, efficiency: f64) -> SchedulerResult {
    SchedulerResult {
        name: name.to_string(),
        throughput: 0,
        avg_time: 0.0,
        avg_idle_time: 0.0,
        avg_backlog_time: 0.0,
        execution_efficiency: efficiency,
        facility_utilization: 0.0,
        reroute_rate: 0.0,
        efficiency_distribution: None,
    }
}

#[test]
fn a_clear_winner_is_reported_alone() {
    let results = vec![result("fcfs", 90.0), result("sjf", 95.0)];
    assert_eq!(find_best_scheduler(&results).name, "sjf");
    assert_eq!(tied_suffix(&results), "");
}

#[test]
fn ties_break_on_the_lowest_name_not_on_table_order() {
    // `coffman` sits last, as it does in ALL_SCHEDULERS; a bare `max_by` would
    // return it. Reversing the input must not change the answer.
    let results = vec![result("adaptive", 100.0), result("coffman", 100.0)];
    assert_eq!(find_best_scheduler(&results).name, "adaptive");

    let reversed = vec![result("coffman", 100.0), result("adaptive", 100.0)];
    assert_eq!(find_best_scheduler(&reversed).name, "adaptive");
}

#[test]
fn a_tie_is_reported_as_tied_not_as_a_win() {
    let results = vec![
        result("adaptive", 100.0),
        result("coffman", 100.0),
        result("lottery", 100.0),
        result("fcfs", 50.0),
    ];
    assert_eq!(tied_suffix(&results), " [+2 tied]");
}

#[test]
fn the_tie_count_matches_the_tolerance_used_by_the_summary() {
    // 0.1 tolerance: 99.95 ties with 100.0, 99.8 does not.
    let results = vec![result("a", 100.0), result("b", 99.95), result("c", 99.8)];
    assert_eq!(count_tied_efficiency(&results, 100.0), 2);
    assert_eq!(tied_suffix(&results), " [+1 tied]");
}

#[test]
fn worst_scheduler_is_unaffected_by_the_tie_break() {
    let results = vec![result("fcfs", 90.0), result("sjf", 95.0)];
    assert_eq!(find_worst_scheduler(&results).name, "fcfs");
}
