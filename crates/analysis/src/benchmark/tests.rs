#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests {
    use crate::benchmark::{
        average_efficiency, collect_efficiency_histogram, compare_schedulers, format_table,
        SchedulerResult,
    };
    use crate::parameters::Parameters;

    /// The `--bench` table's header row and a scheduler row, on a run small enough to
    /// cost nothing across all 29 schedulers.
    #[test]
    fn format_table_produces_output() {
        let params = Parameters {
            bpa_num: 2, ipb_num: 5, samples_min: 1, samples_max: 2, steps_min: 1, steps_max: 2,
            total_experiments: 30, ..Default::default()
        };
        let table = format_table(&compare_schedulers(&params, 99, false));
        assert!(table.contains("Scheduler") && table.contains("Throughput") && table.contains("random"));
    }

    /// Ten 10%-wide bins, with 100% folded into the last rather than an eleventh.
    #[test]
    fn histogram_bins_correctly() {
        let hist = collect_efficiency_histogram(&[5.0, 15.0, 25.0, 35.0, 45.0, 55.0, 65.0, 75.0, 85.0, 95.0, 100.0]);
        assert_eq!(hist.len(), 10);
        assert_eq!((hist[0], hist[1], hist[9]), (1, 1, 2), "95% + 100% share bin 9");
        assert_eq!(collect_efficiency_histogram(&[0.0, 1.0, 5.0, 9.9])[0], 4);
    }

    fn result(execution_efficiency: f64) -> SchedulerResult {
        SchedulerResult {
            name: "test".to_string(), throughput: 100, avg_time: 10.0, avg_idle_time: 5.0,
            avg_backlog_time: 2.0, execution_efficiency, facility_utilization: 50.0,
            reroute_rate: 2.0, efficiency_distribution: None,
        }
    }

    #[test]
    fn average_efficiency_is_the_mean_and_zero_when_empty() {
        assert_eq!(average_efficiency(&[]), 0.0);
        let (a, b) = (result(80.0), result(90.0));
        assert_eq!(average_efficiency(&[&a, &b]), 85.0);
    }
}
