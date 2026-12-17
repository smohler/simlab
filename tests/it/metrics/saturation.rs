//! Execution efficiency must fall as the lab saturates (user ruling, 2026-11-29): its clock
//! starts at the experiment's first plate start, so a plate waiting its turn at an instrument
//! mid-experiment is overhead. Before that ruling the metric deducted every instrument wait
//! from both terms and read 96% on a light week and 94% on a week where plates waited ~145 min
//! per experiment for a turn: it could not see contention at all.
//!
//! Same facility (the default 10x10), same workload shape; only the demand moves. The light
//! week has under a minute of waiting per experiment, so it must still score as near-pure
//! work; the 5 000-experiment week saturates the Single/Long class.

use simlab::parameters::Parameters;
use simlab::{demand, engine, graph, scheduler};

fn exec_eff(total_experiments: usize) -> (f64, f64) {
    let p = Parameters { total_experiments, ..crate::harness::round_the_clock() };
    let g = graph::Graph::build(&p);
    let ev = demand::generate(&p, 42);
    let r = engine::run(&g, &p, &ev, 42, &*scheduler::from_name(&p.scheduler_type));
    (r.execution_efficiency, r.avg_idle_time)
}

#[test]
fn execution_efficiency_falls_as_the_lab_saturates() {
    let (light, light_idle) = exec_eff(900);
    let (heavy, heavy_idle) = exec_eff(5000);
    println!("900 exp: {light:.1}% (idle {light_idle:.1}); 5000 exp: {heavy:.1}% (idle {heavy_idle:.1})");
    assert!(light_idle < 5.0 && heavy_idle > 50.0, "preconditions: light {light_idle:.1}, heavy {heavy_idle:.1}");
    assert!(light > 90.0, "a light week is near-pure work, got {light:.1}%");
    assert!(heavy < 70.0, "a saturated week's waiting must show, got {heavy:.1}%");
}
