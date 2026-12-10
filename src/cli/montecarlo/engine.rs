use crate::cli::tunable;
use rand::SeedableRng;
use rand::rngs::StdRng;
use simlab::distributions::TimingDistribution;
use simlab::{demand, engine, graph, parameters, scheduler};

/// One Monte-Carlo outcome: the drawn parameter value and the resulting metrics.
#[derive(Clone, Copy)]
pub struct Outcome {
    /// The per-rep sampled parameter value. Retained for reproducibility tests
    /// and future per-draw analysis.
    #[cfg_attr(not(test), allow(dead_code))]
    pub drawn: f64,
    pub exec_eff: f64,
    pub fac_util: f64,
}

/// Draw `reps` values from `dist`, run the simulation for each, collect outcomes.
pub fn simulate(
    base: &parameters::Parameters,
    name: &str,
    dist: &TimingDistribution,
    reps: usize,
    seed: u64,
) -> Vec<Outcome> {
    (0..reps)
        .filter_map(|i| run_replication(base, name, dist, seed, i))
        .collect()
}

fn run_replication(
    base: &parameters::Parameters,
    name: &str,
    dist: &TimingDistribution,
    seed: u64,
    rep: usize,
) -> Option<Outcome> {
    let rep_seed = seed.wrapping_add(rep as u64);
    let mut p = base.clone();
    let drawn = inject(&mut p, name, dist, rep_seed);
    if crate::cli::classes::skipped(&format!("{name}={drawn} (rep {rep})"), &p) {
        return None;
    }
    let (exec_eff, fac_util) = run_once(&p, rep_seed);
    Some(Outcome { drawn, exec_eff, fac_util })
}

/// Apply the sampled parameter. For distribution-backed params the whole
/// distribution is injected (experiments vary within the run); otherwise a
/// single value is drawn and applied as a per-rep constant.
fn inject(p: &mut parameters::Parameters, name: &str, dist: &TimingDistribution, seed: u64) -> f64 {
    match tunable::lookup(name).and_then(|t| t.as_distributional()) {
        Some(d) => { d.set_distribution(p, dist.clone()); dist.mean() }
        None => draw_and_apply(p, name, dist, seed),
    }
}

fn draw_and_apply(p: &mut parameters::Parameters, name: &str, dist: &TimingDistribution, seed: u64) -> f64 {
    let mut rng = StdRng::seed_from_u64(seed);
    // Raw (no 0.1 floor): scalar params include probabilities/fractions like
    // fail_rate; each param's apply() enforces its own valid bounds.
    let drawn = dist.sample_raw(&mut rng);
    if let Some(t) = tunable::lookup(name) {
        t.apply(p, drawn);
    }
    drawn
}

fn run_once(p: &parameters::Parameters, seed: u64) -> (f64, f64) {
    let g = graph::Graph::build(p);
    let ev = demand::generate(p, seed);
    let s = scheduler::from_name(&p.scheduler_type);
    let r = engine::run(&g, p, &ev, seed, &*s);
    (r.execution_efficiency, r.facility_utilization)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::montecarlo::spec;

    #[test]
    fn produces_requested_reps() {
        let p = parameters::Parameters::default();
        let (name, dist) = spec::parse("fail_rate=uniform:0.01,0.1").unwrap();
        let out = simulate(&p, &name, &dist, 3, 42);
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn reproducible_for_same_seed() {
        let p = parameters::Parameters::default();
        let (name, dist) = spec::parse("fail_rate=uniform:0.01,0.1").unwrap();
        let a = simulate(&p, &name, &dist, 2, 7);
        let b = simulate(&p, &name, &dist, 2, 7);
        assert_eq!(a[0].drawn, b[0].drawn);
        assert_eq!(a[0].exec_eff, b[0].exec_eff);
    }

    #[test]
    fn distributional_param_injects_whole_distribution() {
        let p = parameters::Parameters::default();
        let (name, dist) = spec::parse("samples=beta:2,5,1,8").unwrap();
        let out = simulate(&p, &name, &dist, 2, 7);
        // Distributional params report the distribution mean, identical each rep.
        assert_eq!(out[0].drawn, out[1].drawn);
    }
}
