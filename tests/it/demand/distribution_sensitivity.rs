//! Integration test: Verify that changing sample distributions MUST change simulation output
//!
//! This test protects against the bug where Beta distributions were being parsed as Uniform,
//! causing all distributions to produce identical results.

use simlab::{demand, engine, graph, parameters};

#[test]
fn test_beta_distributions_produce_different_complexity() {
    let seed = 42;

    // Create params with Beta(1,9) - heavily skewed towards low samples
    let low_dist_json = r#"{"type": "beta", "params": {"alpha": 1.0, "beta": 9.0, "min": 1.0, "max": 8.0}}"#;
    let params_low = parameters::Parameters {
        bpa_num: 10,
        ipb_num: 10,
        samples_min: 1,
        samples_max: 8,
        steps_min: 1,
        steps_max: 1,
        // Contention is what separates the two Betas; N sets the load under the
        // explicit-arrival-rate model (burst_size is retired).
        total_experiments: 200,
        samples_distribution: serde_json::from_str(low_dist_json).unwrap(),
        ..Default::default()
    };

    // Create params with Beta(9,1) - heavily skewed towards high samples
    let mut params_high = params_low.clone();
    let high_dist_json = r#"{"type": "beta", "params": {"alpha": 9.0, "beta": 1.0, "min": 1.0, "max": 8.0}}"#;
    params_high.samples_distribution = serde_json::from_str(high_dist_json).unwrap();

    // Run simulations
    let graph_low = graph::Graph::build(&params_low);
    let events_low = demand::generate(&params_low, seed);
    let scheduler_low = simlab::scheduler::from_name(&params_low.scheduler_type);
    let results_low = engine::run(&graph_low, &params_low, &events_low, seed, &*scheduler_low);

    let graph_high = graph::Graph::build(&params_high);
    let events_high = demand::generate(&params_high, seed);
    let scheduler_high = simlab::scheduler::from_name(&params_high.scheduler_type);
    let results_high = engine::run(&graph_high, &params_high, &events_high, seed, &*scheduler_high);

    // CRITICAL ASSERTIONS: These MUST differ significantly
    let complexity_diff = (results_high.avg_complexity - results_low.avg_complexity).abs();

    assert!(
        complexity_diff > 10.0,
        "Beta(1,9) vs Beta(9,1) complexity must differ by >10 visits/exp. Got {} vs {} (diff: {})",
        results_low.avg_complexity, results_high.avg_complexity, complexity_diff
    );

    // Low samples should have lower complexity (more efficient)
    assert!(
        results_low.avg_complexity < 10.0,
        "Beta(1,9) should produce simple experiments (<10 visits/exp), got {}",
        results_low.avg_complexity
    );

    // High samples should have higher complexity (less efficient)
    assert!(
        results_high.avg_complexity > 20.0,
        "Beta(9,1) should produce complex experiments (>20 visits/exp), got {}",
        results_high.avg_complexity
    );

    // The downstream effect used to be asserted on execution_efficiency, but that
    // metric no longer counts queueing: it is processing / (processing + transit),
    // and both Betas run the same node types over the same hops, so their
    // transit-to-processing ratio is nearly identical (92.85% vs 92.26%). The load
    // difference is real and lands in the two metrics that measure load —
    // utilization 7.78% -> 27.52% and per-experiment queueing 2.1 -> 24.4 min.
    let util_ratio = results_high.facility_utilization / results_low.facility_utilization;
    assert!(
        util_ratio > 2.0,
        "Beta(9,1) does ~4x the work of Beta(1,9), so it must occupy the facility \
         far more: utilization {}% vs {}% ({:.1}x)",
        results_low.facility_utilization, results_high.facility_utilization, util_ratio
    );

    // Queueing is asserted where there is contention to queue for (rebuild slice 5b). On this
    // 10x10 facility the event core's per-instrument queues and load-aware routing leave both
    // weeks almost unqueued (0.34 vs 0.46 min per plate at 1.8% vs 5.5% utilization); the old
    // walk's 2.1 -> 24.4 min was its booking-ahead pile-up, not load. On 4x4, the same two weeks
    // load 16 instruments to 12% and 37%, and there the wider fan-out must queue far more.
    let contended = |p: &parameters::Parameters| {
        let p = parameters::Parameters { bpa_num: 4, ipb_num: 4, trash_probability: 0.0, ..p.clone() };
        let s = simlab::scheduler::from_name(&p.scheduler_type);
        engine::run(&graph::Graph::build(&p), &p, &demand::generate(&p, seed), seed, &*s)
    };
    let (low, high) = (contended(&params_low), contended(&params_high));
    assert!(
        high.avg_idle_time > low.avg_idle_time * 3.0,
        "wider fan-out must queue more on a contended facility: idle {} min vs {} min",
        low.avg_idle_time, high.avg_idle_time
    );
}

#[test]
fn test_distribution_order_in_enum_matters() {
    // This test documents the fix: Beta MUST come before Uniform in the enum
    // to prevent incorrect deserialization

    let beta_json = r#"{"type": "beta", "params": {"alpha": 1.0, "beta": 9.0, "min": 1.0, "max": 8.0}}"#;
    let dist: simlab::distributions::TimingDistribution = serde_json::from_str(beta_json).unwrap();

    // Verify it deserialized as Beta, not Uniform
    match dist {
        simlab::distributions::TimingDistribution::Full { dist_type, .. } => {
            assert!(
                matches!(dist_type, simlab::distributions::DistributionType::Beta),
                "Beta distribution with {{alpha, beta, min, max}} was incorrectly parsed as {:?}",
                dist_type
            );
        }
        _ => panic!("Expected Full distribution with Beta type"),
    }
}
