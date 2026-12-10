use super::*;

fn result(name: &str, eff: f64) -> SchedulerResult {
    SchedulerResult {
        name: name.to_string(),
        throughput: 100,
        avg_time: 10.0,
        avg_idle_time: 5.0,
        avg_backlog_time: 2.0,
        execution_efficiency: eff,
        facility_utilization: 50.0,
        reroute_rate: 2.0,
        efficiency_distribution: None,
    }
}

fn scenario(name: &str, results: &[(&str, f64)]) -> ScenarioReport {
    let all: Vec<(String, f64)> = results.iter().map(|(n, e)| (n.to_string(), *e)).collect();
    let best = results.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    ScenarioReport {
        name: name.to_string(),
        winner: best.0.to_string(),
        loser: String::new(),
        eff: best.1,
        all_results: all,
        top5_histograms: None,
    }
}

#[test]
fn sorting_is_descending_by_efficiency() {
    let results = vec![result("a", 40.0), result("b", 90.0), result("c", 65.0)];
    let sorted = sort_by_efficiency(&results);
    let names: Vec<&str> = sorted.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, vec!["b", "c", "a"]);
}

#[test]
fn overall_winner_ranks_on_the_mean_not_the_win_count() {
    // "a" takes s1 by a mile but collapses in s2 (mean 55); "b" is steady at 60.
    // Ranking is by MEAN, so "b" wins overall even though each scheduler took
    // exactly one scenario — the win count is reported, never ranked on.
    let scenarios = [
        scenario("s1", &[("a", 100.0), ("b", 60.0)]),
        scenario("s2", &[("a", 10.0), ("b", 60.0)]),
    ];
    let (winner, mean, wins) = compute_overall_winner(&scenarios);
    assert_eq!(winner, "b");
    assert_eq!(mean, 60.0);
    assert_eq!(wins, 1, "b took s2 only, yet still wins on the mean");
}

#[test]
fn no_scenarios_means_no_winner() {
    let (winner, mean, wins) = compute_overall_winner(&[]);
    assert_eq!((winner.as_str(), mean, wins), ("none", 0.0, 0));
}

#[test]
fn a_single_scenario_credits_its_winner() {
    let scenarios = [scenario("s1", &[("a", 90.0), ("b", 30.0)])];
    let (winner, mean, wins) = compute_overall_winner(&scenarios);
    assert_eq!((winner.as_str(), mean, wins), ("a", 90.0, 1));
}
