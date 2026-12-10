pub mod engine;
pub mod histogram;
pub mod plot;
pub mod spec;

use crate::cli::args::Cli;
use crate::cli::tunable;
use simlab::distributions::TimingDistribution;
use simlab::parameters;
use std::path::PathBuf;

/// Samples drawn from the input distribution to render its shape.
const INPUT_SAMPLES: usize = 20_000;

pub fn run(params: &parameters::Parameters, cli: &Cli) {
    let raw = cli.montecarlo.as_ref().unwrap();
    let (name, points) = parse_or_exit(raw);
    validate_param(&name);
    let samples = collect_samples(params, cli, &name, &points);
    print_summary(&name, cli.reps, &samples);
    generate_plot(&name, &build_series(&samples));
}

/// Per-swept-value raw data: label, input draws, and both output metrics.
struct SweepSamples {
    label: String,
    input: Vec<f64>,
    exec: Vec<f64>,
    util: Vec<f64>,
}

fn collect_samples(params: &parameters::Parameters, cli: &Cli, name: &str, points: &[spec::SweepPoint]) -> Vec<SweepSamples> {
    let all: Vec<SweepSamples> = points.iter().map(|p| collect_point(params, cli, name, p)).collect();
    let ran: Vec<SweepSamples> = all.into_iter().filter(|s| !s.exec.is_empty()).collect();
    if ran.is_empty() {
        eprintln!("Error: every replication was skipped, so there is nothing to summarise");
        std::process::exit(1);
    }
    ran
}

fn collect_point(params: &parameters::Parameters, cli: &Cli, name: &str, p: &spec::SweepPoint) -> SweepSamples {
    let outcomes = engine::simulate(params, name, &p.dist, cli.reps, cli.seed);
    SweepSamples {
        label: p.label.clone(),
        input: draw_input(&p.dist),
        exec: outcomes.iter().map(|o| o.exec_eff).collect(),
        util: outcomes.iter().map(|o| o.fac_util).collect(),
    }
}

/// Draw many samples from the input distribution to render its shape.
/// Raw (no 0.1 floor) so probability/fraction params render truthfully.
fn draw_input(dist: &TimingDistribution) -> Vec<f64> {
    use rand::SeedableRng;
    let mut rng = rand::rngs::StdRng::seed_from_u64(0);
    (0..INPUT_SAMPLES).map(|_| dist.sample_raw(&mut rng)).collect()
}

/// Build plot series, binning each panel over a shared range so the overlaid
/// per-value histograms align to identical bins and are directly comparable.
fn build_series(samples: &[SweepSamples]) -> Vec<plot::Series> {
    let in_range = pooled_range(samples, |s| &s.input);
    let exec_range = pooled_range(samples, |s| &s.exec);
    let util_range = pooled_range(samples, |s| &s.util);
    samples.iter().map(|s| plot::Series {
        label: s.label.clone(),
        input: histogram::build_ranged(&s.input, in_range.0, in_range.1),
        exec: histogram::build_ranged(&s.exec, exec_range.0, exec_range.1),
        util: histogram::build_ranged(&s.util, util_range.0, util_range.1),
    }).collect()
}

fn pooled_range(samples: &[SweepSamples], pick: impl Fn(&SweepSamples) -> &Vec<f64>) -> (f64, f64) {
    let pooled: Vec<f64> = samples.iter().flat_map(|s| pick(s).iter().copied()).collect();
    histogram::range_for(&pooled)
}

fn validate_param(name: &str) {
    match tunable::lookup(name) {
        Some(t) if t.curve_safe() => (),
        Some(_) => exit_bad_param(name, "defines the instrument-count axis; it cannot be sampled"),
        None => exit_bad_param(name, "is not a parameter you can sample"),
    }
}

fn exit_bad_param(name: &str, reason: &str) -> ! {
    eprintln!("Error: '{}' {}.", name, reason);
    eprintln!("Run 'simlab --curves list' to see valid parameters.");
    std::process::exit(1);
}

fn parse_or_exit(raw: &str) -> (String, Vec<spec::SweepPoint>) {
    spec::parse_sweep(raw).unwrap_or_else(|e| {
        eprintln!("Error: {}", e);
        eprintln!("Format: --montecarlo <param>=<dist>:<args>  (e.g., samples=beta:2,5,1,8)");
        eprintln!("Overlay a swept dist parameter with '|': samples=beta:2|5|9,5,1,8");
        eprintln!("Distributions: constant, normal, lognormal, uniform, gamma, beta, exponential");
        std::process::exit(1);
    })
}

fn print_summary(name: &str, reps: usize, samples: &[SweepSamples]) {
    println!("\n{}", "=".repeat(72));
    println!("MONTE-CARLO: sampling {} ({} reps each)", name, reps);
    println!("{}", "=".repeat(72));
    for s in samples {
        println!("  INPUT {:<12} E[{}]={:.2}  ->  E[exec]={:.2}%  SD[exec]={:.2}  CV[exec]={:.1}%  E[util]={:.2}%",
            s.label, name, histogram::mean(&s.input), histogram::mean(&s.exec),
            histogram::std(&s.exec), histogram::cv(&s.exec), histogram::mean(&s.util));
    }
}

fn generate_plot(name: &str, series: &[plot::Series]) {
    let path = plot_path(name);
    match plot::plot_dual(name, series, &path) {
        Ok(_) => println!("\n✓ Plot saved to: {}", path.display()),
        Err(e) => eprintln!("\n✗ Failed to generate plot: {}", e),
    }
}

fn plot_path(name: &str) -> PathBuf {
    crate::cli::args::output_path(&format!("montecarlo_{}.svg", name.replace('_', "")))
}
