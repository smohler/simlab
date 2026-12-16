//! Local against the fleet stand-in (`fleet::Fleet`): the same run settles in the same order
//! (ENGINE_PLAN 1.5). `Local` knows every answer at submission; the fleet learns them by polling,
//! newest first, and hands them over only when no unanswered task could settle first. On an
//! honest fleet (it works the told duration) that is the order `Local` answers in, so the whole
//! timetable is the same: the S-64 equivalence, by construction, through the core.

use super::fleet::Fleet;
use super::lab::{assert_sane, run_local, run_on, Ran};
use simlab::demand::generate;
use simlab::graph::Graph;
use simlab::parameters::Parameters;
use simlab::scheduler::{Fcfs, Random, Scheduler};

/// A small random-layout facility under a generated week with contention: multi-plate,
/// multi-step plans, two slots per storage node, no failures.
fn week() -> (Graph, Parameters, Vec<simlab::demand::DemandEvent>) {
    let params = Parameters {
        bpa_num: 2, ipb_num: 6, total_experiments: 120, sim_duration: Some(1440.0), samples_min: 1, samples_max: 4,
        steps_min: 1, steps_max: 4, storage_capacity: 2, fail_rate: 0.0, ..crate::harness::round_the_clock()
    };
    let graph = Graph::build(&params);
    let events = generate(&params, 7);
    (graph, params, events)
}

fn same_run(rule: &dyn Scheduler) -> (Ran, Ran, Vec<simlab::transport::Ticket>) {
    let local = run_local(rule, week());
    let s = week();
    let mut fleet = Fleet::new(s.0.nodes.len(), Vec::new());
    let cloud = run_on(rule, s, &mut fleet);
    (local, cloud, fleet.handed())
}

#[test]
fn the_fleet_stand_in_settles_a_week_in_the_order_local_does() {
    for rule in [&Fcfs as &dyn Scheduler, &Random] {
        let (local, cloud, handed) = same_run(rule);
        assert_sane(&local);
        assert_eq!(local.results.completed, 120, "{}: every experiment finished", rule.name());
        let json = |r: &Ran| serde_json::to_string(&r.results.experiments).expect("outcomes serialize");
        assert!(json(&local) == json(&cloud), "{}: the fleet's timetable differs from local's", rule.name());
        let inversions = handed.windows(2).filter(|w| w[1] < w[0]).count();
        assert!(inversions > 0, "{}: every answer came back in submission order, so nothing was reordered", rule.name());
    }
}
