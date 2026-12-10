use crate::parameters::Parameters;

/// Results from comparing all schedulers on the same workload
#[derive(Debug, Clone, serde::Serialize)]
pub struct SchedulerComparison {
    pub parameters: Parameters,
    pub seed: u64,
    pub total_events: usize,
    pub scheduler_results: Vec<SchedulerResult>,
}

/// Per-scheduler performance metrics
#[derive(Debug, Clone, serde::Serialize)]
pub struct SchedulerResult {
    pub name: String,
    pub throughput: usize,
    pub avg_time: f64,
    pub avg_idle_time: f64,
    pub avg_backlog_time: f64,
    #[serde(alias = "system_efficiency")]
    pub execution_efficiency: f64,
    pub facility_utilization: f64,
    pub reroute_rate: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub efficiency_distribution: Option<EfficiencyDistribution>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct EfficiencyDistribution {
    pub min: f64,
    pub p5: f64,
    pub p25: f64,
    pub p50: f64,
    pub p75: f64,
    pub p95: f64,
    pub mean: f64,
    pub variance: f64,
    /// Histogram bin counts: [0-10%, 10-20%, ..., 90-100%]
    pub bins: Vec<usize>,
}

pub(crate) struct PerExperimentMetrics {
    pub mean_efficiency: f64,
    pub worst_efficiency: f64,
    pub p5: f64,
    pub p25: f64,
    pub p50: f64,
    pub p75: f64,
    pub p95: f64,
    pub variance: f64,
    pub histogram: Vec<usize>,
}
