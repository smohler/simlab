use crate::cli::args::Cli;
use crate::cli::{format, plot};
use crate::{demand, engine, graph, parameters, scheduler};

pub fn run_single(params: &parameters::Parameters, cli: &Cli, param: &str, values: &str) {
    let spec = format!("{}={}", param, values);
    let grid = build_grid(&[spec]);
    let (grid, results) = run_grid(params, cli, &grid);
    let fmt = get_format(cli);
    format::print_sweep(&grid, &results, &fmt);

    if cli.plot {
        generate_plot(&grid, &results);
    }
}

fn generate_plot(grid: &[Vec<(String, f64)>], results: &[engine::Results]) {
    let plot_path = super::args::output_path("sweep_plot.svg");

    match plot::plot_to_file(grid, results, &plot_path) {
        Ok(_) => println!("\n✓ Plot saved to: {}", plot_path.display()),
        Err(e) => eprintln!("\n✗ Failed to generate plot: {}", e),
    }
}

fn get_format(cli: &Cli) -> format::Format {
    cli.output.as_ref().map(|s| format::Format::from_str(s)).unwrap_or(format::Format::Table)
}

fn build_grid(specs: &[String]) -> Vec<Vec<(String, f64)>> {
    let param_vals: Vec<Vec<(String, f64)>> = specs.iter().map(|s| parse_spec(s)).collect();
    if param_vals.len() == 1 {
        return param_vals[0].iter().map(|v| vec![v.clone()]).collect();
    }
    cartesian_product(&param_vals)
}

fn parse_spec(spec: &str) -> Vec<(String, f64)> {
    let parts: Vec<_> = spec.split('=').collect();
    let name = parts[0].to_string();
    let vals_str = parts[1];

    if vals_str.contains(':') {
        parse_range(&name, vals_str)
    } else {
        parse_list(&name, vals_str)
    }
}

fn parse_range(name: &str, s: &str) -> Vec<(String, f64)> {
    let parts: Vec<f64> = s.split(':').map(|x| x.parse().unwrap()).collect();
    let (start, end, step) = (parts[0], parts[1], parts[2]);
    let mut vals = Vec::new();
    let mut v = start;
    while v <= end + 1e-9 {
        vals.push((name.to_string(), v));
        v += step;
    }
    vals
}

fn parse_list(name: &str, s: &str) -> Vec<(String, f64)> {
    s.split(',').map(|x| (name.to_string(), x.parse().unwrap())).collect()
}

fn cartesian_product(vecs: &[Vec<(String, f64)>]) -> Vec<Vec<(String, f64)>> {
    if vecs.is_empty() {
        return vec![vec![]];
    }
    let rest = cartesian_product(&vecs[1..]);
    let mut result = Vec::new();
    for item in &vecs[0] {
        for tail in &rest {
            let mut combo = vec![item.clone()];
            combo.extend(tail.clone());
            result.push(combo);
        }
    }
    result
}

/// The grid points that could run, with their results: a point whose lab cannot do the work
/// is skipped with one line naming it (slice 2-refusal), so the two vectors stay parallel.
fn run_grid(
    base: &parameters::Parameters,
    cli: &Cli,
    grid: &[Vec<(String, f64)>],
) -> (Vec<Vec<(String, f64)>>, Vec<engine::Results>) {
    let (mut kept, mut results) = (Vec::new(), Vec::new());
    for combo in grid {
        let p = apply_params(base, combo);
        if crate::cli::classes::skipped(&describe(combo), &p) {
            continue;
        }
        let (g, ev) = build_scenario(&p, cli);
        let s = scheduler::from_name(&p.scheduler_type);
        let r = engine::run(&g, &p, &ev, cli.seed, &*s);
        kept.push(combo.clone());
        results.push(r);
    }
    (kept, results)
}

fn describe(combo: &[(String, f64)]) -> String {
    combo.iter().map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join(", ")
}

fn apply_params(base: &parameters::Parameters, combo: &[(String, f64)]) -> parameters::Parameters {
    let mut p = base.clone();
    for (name, val) in combo {
        apply_param(&mut p, name, *val);
    }
    p
}

fn apply_param(p: &mut parameters::Parameters, name: &str, val: f64) {
    match crate::cli::tunable::lookup(name) {
        Some(t) => t.apply(p, val),
        None => eprintln!("Warning: unknown parameter '{}'", name),
    }
}

fn build_scenario(
    params: &parameters::Parameters,
    cli: &Cli,
) -> (graph::Graph, Vec<demand::DemandEvent>) {
    let g = graph::Graph::build(params);
    let ev = demand::generate(params, cli.seed);
    (g, ev)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_list_single() {
        let r = parse_list("b2b_time", "2.0,20.0");
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].1, 2.0);
    }

    #[test]
    fn parse_range_basic() {
        let r = parse_range("fail_rate", "0.01:0.03:0.01");
        assert_eq!(r.len(), 3);
    }

    #[test]
    fn apply_param_b2b() {
        let mut p = parameters::Parameters::default();
        apply_param(&mut p, "b2b_time", 10.0);
        assert_eq!(p.b2b_time, 10.0);
    }

    #[test]
    fn apply_param_fail() {
        let mut p = parameters::Parameters::default();
        apply_param(&mut p, "fail_rate", 0.05);
        assert_eq!(p.fail_rate, 0.05);
    }

    #[test]
    fn apply_param_dist() {
        let mut p = parameters::Parameters::default();
        apply_param(&mut p, "dist_balance", 0.5);
        assert_eq!(p.dist_balance, 0.5);
    }
}
