//! The lab's hours through the core: outside them nobody starts a new experiment, but one already
//! under way runs on overnight on the lab's automation, every later step starting as by day. A new
//! experiment, submitted at night or still waiting for its first visit at the close, waits for the
//! opening. Every
//! number is worked by hand on [`one`] (one Store, one Centrifuge, one Inc; zero transit): a
//! retrieval is 3 min, a return 1, a measurement 5.

use super::fleet::Fleet;
use super::lab::{assert_sane, chain, one, run_local, run_on, scenario, Ran};
use simlab::demand::{generate, DemandEvent};
use simlab::graph::Graph;
use simlab::parameters::Parameters;
use simlab::scheduler::{from_name, names, Fcfs};

type Week = (Graph, Parameters, Vec<DemandEvent>);

fn staffed(open: f64, close: f64, (graph, params, events): Week) -> Week {
    (graph, Parameters { open_hour: open, close_hour: close, ..params }, events)
}

fn starts(r: &Ran, exp: usize) -> Vec<(String, f64, f64)> {
    r.of(exp).iter().map(|v| (v.instrument.clone().unwrap_or_default(), v.start, v.end)).collect()
}

fn visit(name: &str, start: f64, end: f64) -> (String, f64, f64) {
    (name.to_string(), start, end)
}

/// Open 0-2 (0 to 120). E0 at 0: retrieved 0-3, then incubates 200 from 3, so its step is running
/// at the 120 close and ends at 203, in the night. E0 is under way, so its measurement starts at
/// 203 on the automation and its return at 208. E1, submitted at 150 after the close, is new: it
/// waits for the opening, 1440, though the store stands idle all night.
#[test]
fn an_experiment_under_way_runs_on_after_closing_and_a_new_one_waits_for_the_opening() {
    let both = vec![chain(0.0, &[("Single/Long", 200.0)], None), chain(150.0, &[("Single/Long", 10.0)], None)];
    let r = run_local(&Fcfs, staffed(0.0, 2.0, scenario(&one(), both)));
    assert_eq!(starts(&r, 0), [visit("Store", 0.0, 3.0), visit("Inc", 3.0, 203.0), visit("Inc", 203.0, 208.0), visit("Store", 208.0, 209.0)]);
    assert_eq!(starts(&r, 1)[0], visit("Store", 1440.0, 1443.0));
}

/// Submitted at 300, in the night: admitted, and retrieved at the opening.
#[test]
fn an_arrival_at_night_is_fetched_at_the_opening() {
    let r = run_local(&Fcfs, staffed(0.0, 2.0, scenario(&one(), vec![chain(300.0, &[("Single/Long", 10.0)], None)])));
    assert_eq!(starts(&r, 0)[0], visit("Store", 1440.0, 1443.0));
}

/// A step ready exactly at the close does not start; one ready exactly at the opening does.
#[test]
fn the_close_is_shut_and_the_opening_is_open() {
    let at_close = run_local(&Fcfs, staffed(0.0, 2.0, scenario(&one(), vec![chain(120.0, &[("Single/Long", 10.0)], None)])));
    assert_eq!(starts(&at_close, 0)[0].1, 1440.0);
    let at_open = run_local(&Fcfs, staffed(2.0, 4.0, scenario(&one(), vec![chain(120.0, &[("Single/Long", 10.0)], None)])));
    assert_eq!(starts(&at_open, 0)[0].1, 120.0);
}

/// The same 200-minute step twice, the second declaring `max_wait` or not: the experiment is under
/// way, so either way the second follows at 203, at night, and the held one is on time.
#[test]
fn a_second_step_follows_at_night_held_or_not() {
    let two = [("Single/Long", 200.0), ("Single/Long", 50.0)];
    let held = run_local(&Fcfs, staffed(0.0, 2.0, scenario(&one(), vec![chain(0.0, &two, Some(0.0))])));
    assert_eq!(starts(&held, 0)[2], visit("Inc", 203.0, 253.0));
    assert_eq!(held.results.time_sensitive.late, 0);
    let untimed = run_local(&Fcfs, staffed(0.0, 2.0, scenario(&one(), vec![chain(0.0, &two, None)])));
    assert_eq!(starts(&untimed, 0)[2], visit("Inc", 203.0, 253.0));
}

/// A generated week with contention and failures.
fn week() -> Week {
    let params = Parameters {
        bpa_num: 2, ipb_num: 6, total_experiments: 60, samples_min: 1, samples_max: 3, steps_min: 1, steps_max: 3, fail_rate: 0.05, ..crate::harness::round_the_clock()
    };
    let graph = Graph::build(&params);
    let events = generate(&params, 7);
    (graph, params, events)
}

/// Under every rule, no experiment of a generated week STARTS outside 8 to 18 (its first visit),
/// some later visits start at night on the automation, and the week finishes.
#[test]
fn no_rule_starts_a_new_experiment_outside_the_hours() {
    for name in names() {
        let (graph, params, _) = week();
        let params = Parameters { scheduler_type: name.to_string(), ..params };
        let events = generate(&params, 7);
        let r = run_local(from_name(name).as_ref(), staffed(8.0, 18.0, (graph, params, events)));
        assert_sane(&r);
        assert_eq!(r.results.completed, 60, "{name}");
        let chute = |id: usize| r.graph.nodes[id].traits.capacity == simlab::graph::NodeCapacity::Trash;
        let of_day = |t: f64| t.rem_euclid(1440.0);
        for e in 0..60 {
            let first = r.of(e).iter().map(|v| v.start).fold(f64::INFINITY, f64::min);
            assert!((480.0 - 1e-6..1080.0).contains(&of_day(first)), "{name}: experiment {e} started at {first}");
        }
        let night = |t: f64| !(480.0 - 1e-6..1080.0).contains(&of_day(t));
        assert!(r.rows.iter().any(|v| !chute(v.node) && night(v.start)), "{name}: nothing ran on at night");
    }
}

/// 0 to 24 and equal hours are the run without hours, to the last bit.
#[test]
fn round_the_clock_is_the_run_without_hours() {
    let json = |w: Week| serde_json::to_string(&run_local(&Fcfs, w).results.experiments).expect("outcomes serialize");
    let plain = json(week());
    assert!(json(staffed(9.0, 9.0, week())) == plain && json(staffed(0.0, 24.0, week())) == plain);
}

/// Local and the fleet stand-in settle a staffed week identically, as `order` pins round the clock.
#[test]
fn the_fleet_stand_in_keeps_the_hours_local_keeps() {
    let quiet = || {
        let (graph, params, events) = staffed(8.0, 18.0, week());
        (graph, Parameters { fail_rate: 0.0, ..params }, events)
    };
    let json = |r: &Ran| serde_json::to_string(&r.results.experiments).expect("outcomes serialize");
    let s = quiet();
    let mut fleet = Fleet::new(s.0.nodes.len(), Vec::new());
    assert!(json(&run_on(&Fcfs, s, &mut fleet)) == json(&run_local(&Fcfs, quiet())));
}
