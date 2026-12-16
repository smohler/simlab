use crate::cli::args::Cli;
use crate::{demand, engine, graph, parameters, scheduler};

pub fn run(cli: &Cli) {
    let path1 = std::path::PathBuf::from(&cli.compare[1]);
    let path2 = std::path::PathBuf::from(&cli.compare[2]);
    let p1 = load_params(&path1);
    let p2 = load_params(&path2);
    print_diff(&p1, &p2);
    let r1 = run_sim(&p1, cli);
    let r2 = run_sim(&p2, cli);
    print_results(&r1, &r2);
}

fn load_params(path: &std::path::PathBuf) -> parameters::Parameters {
    parameters::Parameters::from_file(path).unwrap_or_else(|e| {
        eprintln!("Error loading {}: {}", path.display(), e);
        std::process::exit(1);
    })
}

fn run_sim(params: &parameters::Parameters, cli: &Cli) -> engine::Results {
    crate::cli::classes::require(params);
    let g = graph::Graph::build(params);
    let ev = demand::generate(params, cli.seed);
    let s = scheduler::from_name(&params.scheduler_type);
    engine::run(&g, params, &ev, cli.seed, &*s)
}

fn print_diff(p1: &parameters::Parameters, p2: &parameters::Parameters) {
    println!("\n=== Configuration Diff ===");
    println!("Parameter   | Baseline | Variant  | Change");
    println!("------------|----------|----------|--------");
    print_param("b2b_time", p1.b2b_time, p2.b2b_time);
    print_param("i2i_time", p1.i2i_time, p2.i2i_time);
    print_param("fail_rate", p1.fail_rate, p2.fail_rate);
    print_param("downtime", p1.downtime, p2.downtime);
    print_param("dist_balance", p1.dist_balance, p2.dist_balance);
}

fn print_param(name: &str, v1: f64, v2: f64) {
    let change = if (v1 - v2).abs() < 1e-6 {
        "(same)".to_string()
    } else {
        format!("{:+.1}%", ((v2 - v1) / v1) * 100.0)
    };
    println!("{:<11} | {:>8.2} | {:>8.2} | {}", name, v1, v2, change);
}

fn print_results(r1: &engine::Results, r2: &engine::Results) {
    println!("\n=== Results ===");
    println!("Metric      | Baseline | Variant  | Delta");
    println!("------------|----------|----------|-------");
    print_metric("Avg Time", r1.avg_time, r2.avg_time, "min");
    print_metric("Efficiency", r1.execution_efficiency, r2.execution_efficiency, "%");
}

fn print_metric(name: &str, v1: f64, v2: f64, unit: &str) {
    let delta = ((v2 - v1) / v1) * 100.0;
    let sig = if delta.abs() > 5.0 { " *" } else { "" };
    println!("{:<11} | {:>6.1} {} | {:>6.1} {} | {:>+6.1}%{}",
        name, v1, unit, v2, unit, delta, sig);
}

/// Under a comparison on a lab with one-batch cells: what the rules can decide there.
pub fn print_cells_note(cells: &[String]) {
    if cells.is_empty() {
        return;
    }
    println!("\nOne-batch cells ({}): one batch per copy, one instrument of each kind, so a rule picks only", cells.join(", "));
    println!("which waiting batch enters next and which free copy it gets. Rules that only route, admitting");
    println!("first come first served, run these cells at fcfs's times (the copy they pick may differ).");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_params_default() {
        let p = parameters::Parameters::default();
        assert!(p.b2b_time > 0.0);
    }
}
