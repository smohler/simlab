use crate::benchmark::{SchedulerComparison, SchedulerResult};
use std::fs;
use std::path::Path;

pub mod carriers;
mod descs;
mod output;
pub mod schedule;
mod stats;
mod template;

pub(crate) use descs::scheduler_desc;

use stats::{compute_overall_winner, compute_rank_variance, loser, sort_by_efficiency, winner};

#[derive(Debug, serde::Serialize)]
pub struct BenchmarkReport {
    pub timestamp: String,
    pub type_name: String,
    pub scenarios: Vec<ScenarioReport>,
    pub winner: String,
    pub mean_efficiency: f64,
    pub wins: usize,
    pub rank_variance: Option<f64>,
}

#[derive(Debug, serde::Serialize)]
pub struct ScenarioReport {
    pub name: String,
    pub winner: String,
    pub loser: String,
    pub eff: f64,
    pub all_results: Vec<(String, f64)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top5_histograms: Option<Vec<SchedulerHistogram>>,
}

#[derive(Debug, serde::Serialize)]
pub struct SchedulerHistogram {
    pub name: String,
    pub efficiency: f64,
    pub bins: Vec<usize>,
    pub p5: f64,
    pub p50: f64,
    pub p95: f64,
}

/// Write the report's three files into `dir`, made if missing. The caller chooses it: a checkout's
/// `docs/benchmarks`, or the current directory for a CLI installed outside one (#8).
pub fn save(dir: &Path, type_name: &str, scenarios: Vec<(String, SchedulerComparison)>) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let ts = timestamp();
    let report = build(&ts, type_name, &scenarios);
    output::write_all(dir, &report)?;
    output::log_success(dir);
    Ok(())
}

fn timestamp() -> String {
    chrono::Utc::now().format("%Y%m%d_%H%M%S").to_string()
}

fn build(ts: &str, tn: &str, scens: &[(String, SchedulerComparison)]) -> BenchmarkReport {
    let scenarios: Vec<_> = scens
        .iter()
        .map(|(name, comp)| scenario(name, comp))
        .collect();
    let (winner, mean_eff, wins) = compute_overall_winner(&scenarios);
    let rank_variance = if scens.len() > 1 {
        Some(compute_rank_variance(scens))
    } else {
        None
    };
    BenchmarkReport {
        timestamp: ts.to_string(),
        type_name: tn.to_string(),
        scenarios,
        winner,
        mean_efficiency: mean_eff,
        wins,
        rank_variance,
    }
}

fn scenario(name: &str, comp: &SchedulerComparison) -> ScenarioReport {
    let w = winner(&comp.scheduler_results);
    let l = loser(&comp.scheduler_results);
    let mut all: Vec<_> = comp
        .scheduler_results
        .iter()
        .map(|r| (r.name.clone(), r.execution_efficiency))
        .collect();
    all.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    let top5_histograms = extract_top5_histograms(comp);

    ScenarioReport {
        name: name.to_string(),
        winner: w.name.clone(),
        loser: l.name.clone(),
        eff: w.execution_efficiency,
        all_results: all,
        top5_histograms,
    }
}

fn extract_top5_histograms(comp: &SchedulerComparison) -> Option<Vec<SchedulerHistogram>> {
    let sorted = sort_by_efficiency(&comp.scheduler_results);
    let histograms = build_histogram_vec(&sorted);
    if histograms.is_empty() {
        None
    } else {
        Some(histograms)
    }
}

fn build_histogram_vec(sorted: &[&SchedulerResult]) -> Vec<SchedulerHistogram> {
    sorted
        .iter()
        .take(5)
        .filter_map(|r| {
            r.efficiency_distribution
                .as_ref()
                .map(|dist| SchedulerHistogram {
                    name: r.name.clone(),
                    efficiency: r.execution_efficiency,
                    bins: dist.bins.clone(),
                    p5: dist.p5,
                    p50: dist.p50,
                    p95: dist.p95,
                })
        })
        .collect()
}

