//! A run's aggregates are consistent with its own outcomes, and the wait it reports
//! tracks provisioning. Replaces `basics.rs`, `load.rs` and `bounds.rs`, which
//! asserted the aggregates one per test and printed capacity diagnostics; the
//! physical wait bound they checked loosely is pinned exactly by `tests/busyratchet.rs`.

use crate::demand;
use crate::engine::runner::run;
use crate::engine::types::Results;
use crate::graph::Graph;
use crate::parameters::Parameters;
use crate::scheduler::Random;

fn run_on(p: &Parameters) -> Results {
    run(&Graph::build(p), p, &demand::generate(p, 42), 42, &Random)
}

/// `n` experiments on a `b`x`i` facility at the default workload ranges.
/// Staffed round the clock: these measure waiting against provisioning, not against closing time
/// (the default hours are a working day).
fn facility(b: usize, i: usize, n: usize) -> Parameters {
    Parameters { samples: 1, steps: 1, bpa_num: b, ipb_num: i, total_experiments: n, trash_probability: 0.0, open_hour: 0.0, close_hour: 24.0, ..Default::default() }
}

#[test]
fn a_run_completes_every_experiment_and_its_aggregates_agree() {
    let p = Parameters { total_experiments: 200, ..Default::default() };
    let r = run_on(&p);
    assert_eq!((r.completed, r.experiments.len()), (r.total, r.total));
    assert!(r.total > 0 && r.avg_time > 0.0 && r.sim_span > 0.0);
    assert_eq!(r.timeline.len(), (r.sim_span / 60.0).ceil() as usize);
    assert!((r.timeline.last().unwrap().t - r.sim_span).abs() < 1e-9);
    let again = run_on(&p);
    assert_eq!((again.total, again.rerouted, again.avg_time), (r.total, r.rerouted, r.avg_time), "same seed");
}

/// 3x4 has three SingleSample measurement nodes; 200 experiments load them ~20%
/// (S-139: the inherited 900 put 89% on the bottleneck, so the queue was physical).
/// A 10x20 facility waits even less; a 2x4 one carrying fixed 4x3 workloads queues
/// (demand draws the `*_min/max` ranges, not the scalars, so those are pinned).
#[test]
fn wait_tracks_provisioning() {
    assert!(run_on(&facility(3, 4, 200)).avg_idle_time < 30.0, "minimal facility, served load");
    assert!(run_on(&facility(10, 20, 200)).avg_idle_time < 20.0, "overprovisioned");
    let heavy = Parameters { samples: 4, steps: 3, samples_min: 4, samples_max: 4, steps_min: 3, steps_max: 3, ..facility(2, 4, 900) };
    let under = run_on(&heavy);
    assert!(under.avg_idle_time > 100.0 || under.avg_backlog_time > 10.0,
        "underprovisioned: idle={:.1}, backlog={:.1}", under.avg_idle_time, under.avg_backlog_time);
}
