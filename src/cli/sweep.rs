#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;

use simlab::{demand, engine, graph, parameters};

use super::args::Cli;
use super::output::pct;

pub struct SweepPoint {
    pub dist_balance: f64,
    pub avg_time: f64,
    pub rerouted_pct: f64,
}

#[cfg(not(target_arch = "wasm32"))]
pub fn run_sweep(base: &parameters::Parameters, cli: &Cli, steps: u32) {
    let n = steps.max(2) as usize;
    print_header(n);
    let points: Vec<SweepPoint> = (0..n)
        .into_par_iter()
        .filter_map(|i| sweep_point(base, cli.seed, i, n))
        .collect();
    for point in &points {
        print_point(point);
    }
    print_summary(&points);
}

#[cfg(target_arch = "wasm32")]
pub fn run_sweep(base: &parameters::Parameters, cli: &Cli, steps: u32) {
    let n = steps.max(2) as usize;
    print_header(n);
    let mut points = Vec::new();
    for i in 0..n {
        let Some(point) = sweep_point(base, cli.seed, i, n) else { continue };
        print_point(&point);
        points.push(point);
    }
    print_summary(&points);
}

fn print_header(n: usize) {
    println!("Sweeping dist_balance 0.0 → 1.0 ({n} steps)\n");
    println!(
        "{:<14} {:>10} {:>12}",
        "dist_balance", "avg_time", "rerouted_%"
    );
    println!("{}", "-".repeat(38));
}

fn sweep_point(base: &parameters::Parameters, seed: u64, i: usize, n: usize) -> Option<SweepPoint> {
    let bal = i as f64 / (n - 1) as f64;
    let mut params = base.clone();
    params.dist_balance = bal;
    if crate::cli::classes::skipped(&format!("dist_balance={bal:.2}"), &params) {
        return None;
    }
    let g = graph::Graph::build(&params);
    let events = demand::generate(&params, seed);
    let scheduler = crate::scheduler::from_name(&params.scheduler_type);
    let r = engine::run(&g, &params, &events, seed, &*scheduler);
    Some(SweepPoint {
        dist_balance: bal,
        avg_time: r.avg_time,
        rerouted_pct: pct(r.rerouted, r.completed),
    })
}

fn print_point(p: &SweepPoint) {
    println!(
        "{:<14.2} {:>10.1} {:>11.1}%",
        p.dist_balance, p.avg_time, p.rerouted_pct
    );
}

fn print_summary(points: &[SweepPoint]) {
    if points.is_empty() {
        return;
    }
    let (min_time, max_time, range) = compute_time_range(points);
    let best = find_best_point(points);
    print_summary_stats(min_time, max_time, range, best);
}

fn compute_time_range(points: &[SweepPoint]) -> (f64, f64, f64) {
    let times: Vec<f64> = points.iter().map(|p| p.avg_time).collect();
    let min_time = times.iter().copied().fold(f64::INFINITY, f64::min);
    let max_time = times.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    (min_time, max_time, max_time - min_time)
}

fn find_best_point(points: &[SweepPoint]) -> &SweepPoint {
    points
        .iter()
        .min_by(|a, b| a.avg_time.partial_cmp(&b.avg_time).unwrap())
        .unwrap()
}

fn print_summary_stats(min_time: f64, max_time: f64, range: f64, best: &SweepPoint) {
    println!("\n{}", "-".repeat(38));
    println!("Summary:");
    println!(
        "  range:         {:.1} min  ({:.1} → {:.1})",
        range, min_time, max_time
    );
    println!(
        "  best:          {:.2} @ {:.1} min",
        best.dist_balance, best.avg_time
    );
    println!("  reroute@best:  {:.1}%", best.rerouted_pct);
}
