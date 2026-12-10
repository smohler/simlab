use crate::cli::args::Cli;
use crate::cli::format;
use crate::{demand, engine, graph, parameters, scheduler};

pub fn run(params: &parameters::Parameters, cli: &Cli) {
    let param_name = cli.sensitivity.as_ref().unwrap();
    let factors = cli.factors.clone().unwrap_or_else(default_factors);
    let baseline = get_baseline(params, param_name);
    let (factors, results) = run_sensitivity(params, cli, param_name, &factors, baseline);
    let fmt = get_format(cli);
    print_sensitivity(param_name, baseline, &factors, &results, &fmt);
}

fn default_factors() -> Vec<f64> {
    vec![0.1, 1.0, 10.0]
}

fn get_baseline(params: &parameters::Parameters, name: &str) -> f64 {
    match name {
        "b2b_time" => params.b2b_time,
        "i2i_time" => params.i2i_time,
        "fail_rate" => params.fail_rate,
        "downtime" => params.downtime,
        "dist_balance" => params.dist_balance,
        _ => 0.0,
    }
}

fn run_sensitivity(
    base: &parameters::Parameters,
    cli: &Cli,
    name: &str,
    factors: &[f64],
    baseline: f64,
) -> (Vec<f64>, Vec<engine::Results>) {
    let mut kept = Vec::new();
    let mut results = Vec::new();
    for &f in factors {
        if let Some(r) = run_one(base, cli, name, baseline * f) {
            kept.push(f);
            results.push(r);
        }
    }
    (kept, results)
}

/// `None` when the point's lab cannot do the work: skipped with one line naming it.
fn run_one(base: &parameters::Parameters, cli: &Cli, name: &str, val: f64) -> Option<engine::Results> {
    let mut p = base.clone();
    if let Some(t) = crate::cli::tunable::lookup(name) {
        t.apply(&mut p, val);
    }
    if crate::cli::classes::skipped(&format!("{name}={val}"), &p) {
        return None;
    }
    let (g, ev) = build_scenario(&p, cli);
    let s = scheduler::from_name(&p.scheduler_type);
    Some(engine::run(&g, &p, &ev, cli.seed, &*s))
}

fn build_scenario(
    params: &parameters::Parameters,
    cli: &Cli,
) -> (graph::Graph, Vec<demand::DemandEvent>) {
    let g = graph::Graph::build(params);
    let ev = demand::generate(params, cli.seed);
    (g, ev)
}

fn get_format(cli: &Cli) -> format::Format {
    cli.output.as_ref().map(|s| format::Format::from_str(s)).unwrap_or(format::Format::Table)
}

fn print_sensitivity(
    name: &str,
    baseline: f64,
    factors: &[f64],
    results: &[engine::Results],
    fmt: &format::Format,
) {
    if results.is_empty() {
        eprintln!("No point of this sensitivity could run: every one was skipped.");
        return;
    }
    match fmt {
        format::Format::Table => print_table(name, baseline, factors, results),
        format::Format::Json => print_json(name, baseline, factors, results),
        format::Format::Csv => print_csv(name, baseline, factors, results),
    }
}

fn print_table(name: &str, baseline: f64, factors: &[f64], results: &[engine::Results]) {
    println!("\nParameter | Factor | Baseline | New Value | Avg Time | Delta%");
    println!("----------|--------|----------|-----------|----------|-------");
    let anchor = results.get(1).unwrap_or(&results[0]).avg_time;
    let base_time = results.iter().find(|r| (r.avg_time - anchor).abs() < 0.1)
        .map(|r| r.avg_time).unwrap_or(anchor);
    for (i, (&f, r)) in factors.iter().zip(results.iter()).enumerate() {
        let new_val = baseline * f;
        let delta = calc_delta(base_time, r.avg_time);
        println!("{:<9} | {:>5.1}× | {:>8.2} | {:>9.2} | {:>6.1} min| {:>6.1}%",
            if i == 0 { name } else { "" }, f, baseline, new_val, r.avg_time, delta);
    }
}

fn print_json(name: &str, baseline: f64, factors: &[f64], results: &[engine::Results]) {
    use serde_json::json;
    let data: Vec<_> = factors.iter().zip(results.iter()).map(|(&f, r)| {
        json!({
            "parameter": name,
            "factor": f,
            "baseline": baseline,
            "new_value": baseline * f,
            "avg_time": r.avg_time,
            "efficiency": r.execution_efficiency,
        })
    }).collect();
    println!("{}", serde_json::to_string_pretty(&data).unwrap());
}

fn print_csv(name: &str, baseline: f64, factors: &[f64], results: &[engine::Results]) {
    println!("parameter,factor,baseline,new_value,avg_time,efficiency");
    for (&f, r) in factors.iter().zip(results.iter()) {
        println!("{},{},{},{},{},{}",
            name, f, baseline, baseline * f, r.avg_time, r.execution_efficiency);
    }
}

fn calc_delta(base: f64, val: f64) -> f64 {
    ((val - base) / base) * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_factors_len() {
        assert_eq!(default_factors().len(), 3);
    }

    #[test]
    fn get_baseline_b2b() {
        let p = parameters::Parameters::default();
        assert!(get_baseline(&p, "b2b_time") > 0.0);
    }

    #[test]
    fn calc_delta_positive() {
        let d = calc_delta(100.0, 110.0);
        assert!((d - 10.0).abs() < 0.01);
    }

    #[test]
    fn registry_applies_b2b() {
        let mut p = parameters::Parameters::default();
        crate::cli::tunable::lookup("b2b_time").unwrap().apply(&mut p, 5.0);
        assert_eq!(p.b2b_time, 5.0);
    }
}
