use crate::cli::{args::Cli, curvesplot, tunable};
use simlab::{demand, engine, graph, parameters, scheduler};
use std::path::PathBuf;

// Instrument counts spanning realistic facilities up to the large capacity
// needed to close the scissor for high-complexity workloads (e.g. steps=5,
// which stays contention-bound below ~1000 instruments).
const INSTRUMENT_COUNTS: [usize; 5] = [50, 150, 400, 700, 1000];

#[derive(Clone)]
pub struct CurvePoint {
    pub total_instruments: usize,
    pub exec_eff: f64,
    pub fac_util: f64,
}

pub fn run(params: &parameters::Parameters, cli: &Cli) {
    let spec = cli.curves.as_ref().unwrap();
    if spec == "list" {
        print_sweepable();
        return;
    }
    let (name, values) = parse_spec(spec);
    validate_param(&name);
    let curves = compute_curves(params, cli, &name, &values);
    print_summary(&name, &curves);
    generate_plot(&curves, &name);
}

fn print_sweepable() {
    println!("\nSweepable parameters (use --curves <param>=v1,v2,...):\n");
    for t in tunable::registry().iter().filter(|t| t.curve_safe()) {
        println!("  {:<18} {}", t.name(), t.describe());
    }
    println!("\nExample: simlab --curves fail_rate=0.01,0.05,0.1");
}

fn validate_param(name: &str) {
    match tunable::lookup(name) {
        Some(t) if t.curve_safe() => (),
        Some(_) => exit_bad_param(name, "defines the instrument-count axis; it cannot be swept"),
        None => exit_bad_param(name, "is not a sweepable parameter"),
    }
}

fn exit_bad_param(name: &str, reason: &str) -> ! {
    eprintln!("Error: '{}' {}.", name, reason);
    eprintln!("Run 'simlab --curves list' to see valid parameters.");
    std::process::exit(1);
}

fn parse_spec(spec: &str) -> (String, Vec<f64>) {
    let (name, vals) = spec.split_once('=').unwrap_or_else(|| {
        eprintln!("Error: curves format must be param=v1,v2,v3 (e.g., samples=1,2,4,8)");
        eprintln!("Run 'simlab --curves list' to see valid parameters.");
        std::process::exit(1);
    });
    let parsed = vals.split(',').map(parse_value).collect();
    (name.to_string(), parsed)
}

fn parse_value(s: &str) -> f64 {
    s.trim().parse().unwrap_or_else(|_| {
        eprintln!("Error: '{}' is not a valid number", s.trim());
        std::process::exit(1);
    })
}

fn compute_curves(
    params: &parameters::Parameters,
    cli: &Cli,
    name: &str,
    values: &[f64],
) -> Vec<(f64, Vec<CurvePoint>)> {
    values.iter()
        .map(|&val| (val, compute_curve(params, cli, name, val)))
        .collect()
}

fn compute_curve(
    params: &parameters::Parameters,
    cli: &Cli,
    name: &str,
    val: f64,
) -> Vec<CurvePoint> {
    INSTRUMENT_COUNTS.iter()
        .filter_map(|&total| compute_point(params, cli, name, val, total))
        .collect()
}

fn compute_point(
    base: &parameters::Parameters,
    cli: &Cli,
    name: &str,
    val: f64,
    total: usize,
) -> Option<CurvePoint> {
    let p = build_point_params(base, name, val, total);
    if crate::cli::classes::skipped(&format!("{name}={val} at {total} instruments"), &p) {
        return None;
    }
    let g = graph::Graph::build(&p);
    let ev = demand::generate(&p, cli.seed);
    let s = scheduler::from_name(&p.scheduler_type);
    let r = engine::run(&g, &p, &ev, cli.seed, &*s);
    Some(CurvePoint {
        total_instruments: total,
        exec_eff: r.execution_efficiency,
        fac_util: r.facility_utilization,
    })
}

fn build_point_params(
    base: &parameters::Parameters,
    name: &str,
    val: f64,
    total: usize,
) -> parameters::Parameters {
    let (benches, ipb) = factorize(total);
    let mut p = base.clone();
    if let Some(t) = tunable::lookup(name) {
        t.apply(&mut p, val); // name pre-validated in validate_param
    }
    p.bpa_num = benches;
    p.ipb_num = ipb;
    p
}

fn factorize(total: usize) -> (usize, usize) {
    let sqrt = (total as f64).sqrt() as usize;
    for benches in (2..=sqrt).rev() {
        if total.is_multiple_of(benches) {
            return (benches, total / benches);
        }
    }
    (1, total)
}

fn print_summary(name: &str, curves: &[(f64, Vec<CurvePoint>)]) {
    println!("\n{}", "=".repeat(60));
    println!("EFFICIENCY CURVES vs Total Instruments (varying {})", name);
    println!("{}", "=".repeat(60));
    for (val, curve) in curves {
        print_curve_row(name, *val, curve);
    }
}

fn print_curve_row(name: &str, val: f64, curve: &[CurvePoint]) {
    let Some(best) = curve.iter().max_by(|a, b| a.exec_eff.partial_cmp(&b.exec_eff).unwrap()) else {
        println!("  {} = {:<8.2} no instrument count could do the work (see the skipped lines)", name, val);
        return;
    };
    println!("  {} = {:<8.2} best exec {:.1}% at {} instruments",
        name, val, best.exec_eff, best.total_instruments);
}

fn generate_plot(curves: &[(f64, Vec<CurvePoint>)], name: &str) {
    let path = plot_path(name);
    match curvesplot::plot_curves(curves, name, &path) {
        Ok(_) => println!("\n✓ Plot saved to: {}", path.display()),
        Err(e) => eprintln!("\n✗ Failed to generate plot: {}", e),
    }
}

fn plot_path(name: &str) -> PathBuf {
    crate::cli::args::output_path(&format!("curves_{}.svg", name.replace('_', "")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_spec_basic() {
        let (name, vals) = parse_spec("samples=1,2,4,8");
        assert_eq!(name, "samples");
        assert_eq!(vals, vec![1.0, 2.0, 4.0, 8.0]);
    }

    #[test]
    fn factorize_perfect_square() {
        assert_eq!(factorize(100), (10, 10));
    }

    #[test]
    fn factorize_prime() {
        assert_eq!(factorize(101), (1, 101));
    }

    #[test]
    fn compute_curve_has_all_points() {
        use clap::Parser;
        let p = parameters::Parameters::default();
        let cli = Cli::parse_from(vec!["simlab", "--curves", "samples=1"]);
        let curve = compute_curve(&p, &cli, "samples", 1.0);
        assert_eq!(curve.len(), INSTRUMENT_COUNTS.len());
    }
}
