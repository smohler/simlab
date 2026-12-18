//! Carriers (`[[carrier]]`, `engine/core/carry`), worked by hand on two benches: a Store on bench
//! A (a retrieval is 3 min, a return 1), one incubator `Inc` of 5 min on bench B, a chute,
//! transit 1 min within a bench and 3 between, and one-plate experiments that are never measured.
//! `doors.rs` works holding, blocking and stowing on the same lab.

use super::lab::{assert_sane, run_local, scenario, Ran};
use simlab::scheduler::Fcfs;

/// The lab, with the given carrier tables.
pub fn lab(carriers: &str) -> String {
    let head = "[lab]\nname = \"carry\"\n[transit]\nwithin_bench = 1.0\nbetween_benches = 3.0\n";
    let a = "[[bench]]\nname = \"A\"\ninstruments = [\n  { name = \"Store\", capacity = \"single\", duration = \"short\", processing_time = 1.0 },\n  { name = \"Bin\", capacity = \"trash\" },\n]\n";
    let b = "[[bench]]\nname = \"B\"\ninstruments = [{ name = \"Inc\", capacity = \"single\", duration = \"long\", processing_time = 5.0 }]\n";
    format!("{head}{carriers}\n{a}{b}")
}

/// The lab with `stack` on Inc.
pub fn stacked(carriers: &str, stack: usize) -> String {
    lab(carriers).replace("processing_time = 5.0 }", &format!("processing_time = 5.0, stack = {stack} }}"))
}

pub const ONE_ARM: &str = "[[carrier]]\nname = \"Arm\"\nkind = \"robot\"\ncount = 1";

/// `n` one-plate experiments at 0, each incubating 5 min, none measured.
pub fn week(n: usize) -> Vec<serde_json::Value> {
    let step = serde_json::json!({ "kind": "incubate", "samples": [0], "deps": [], "duration": 5.0 });
    vec![serde_json::json!({ "samples": 1, "submit_time": 0.0, "steps": [step], "measure": [] }); n]
}

pub fn starts(r: &Ran, name: &str) -> Vec<f64> {
    r.at(name).iter().map(|v| v.start).collect()
}

/// No carrier: E0 is retrieved 0-3 and reaches Inc 3 min later, at 6; E1, retrieved 3-6, at 9,
/// waits for E0 to end at 11. The run reports no carriers.
#[test]
fn without_carriers_a_move_is_its_transit() {
    let r = run_local(&Fcfs, scenario(&lab(""), week(2)));
    assert_sane(&r);
    assert_eq!(starts(&r, "Inc"), [6.0, 11.0]);
    assert!(r.results.carriers.is_none());
}

/// One arm, starting at the Store. E0 asks to go to Inc at 3; the arm carries it 3-6 (no empty
/// leg), and Inc serves it 6-11. E1 asks at 6, when the arm has just delivered E0 at Inc: it goes
/// back empty (6-9) and brings E1 at 12, so E1 starts at 12, not 11. E0's return, asked at 11,
/// waits for the arm until 12 and reaches the Store at 15 (returned 15-16); E1's, asked at 17,
/// finds the arm at the Store: 3 empty and 3 loaded, home at 23, returned 23-24.
/// Four moves, busy 3 + 6 + 3 + 6 = 18 of the run's 24 minutes: 75 %; moves waited 1 minute in
/// all (E0's return). A finished plate waits inside Inc for the arm: E0 11-12 and E1 17-20,
/// blocked 4 minutes in all. One delivery found Inc idle and empty: E0 at 6 (asked at 3, Inc idle
/// since the start: 3 min); E1's at 12 found E0 still inside. Per experiment: 0.5 late deliveries,
/// 1.5 minutes late, 2 minutes blocked; the arm, the busiest kind, 75 %.
#[test]
fn one_unit_carries_one_plate_at_a_time() {
    let r = run_local(&Fcfs, scenario(&lab(ONE_ARM), week(2)));
    assert_sane(&r);
    assert_eq!(starts(&r, "Inc"), [6.0, 12.0]);
    assert_eq!(starts(&r, "Store"), [0.0, 3.0, 15.0, 23.0]);
    let c = r.results.carriers.as_ref().expect("a lab with carriers reports them");
    let arm = &c.kinds[0];
    assert_eq!((arm.name.as_str(), arm.kind.as_str(), arm.count), ("Arm", "robot", 1));
    assert_eq!((arm.moves, arm.busy_minutes, arm.working_minutes, arm.busy_pct, arm.waited_minutes), (4, 18.0, 24.0, 75.0, 1.0));
    assert_eq!((c.late_deliveries, c.late_minutes, c.blocked_minutes), (1, 3.0, 4.0));
    let p = c.per_experiment;
    assert_eq!((p.late_deliveries, p.late_minutes, p.holding_minutes, p.blocked_minutes, p.busiest_pct), (0.5, 1.5, 0.0, 2.0, 75.0), "each over the 2 experiments");
}

/// One person whose shift opens at 00:10. E0 is retrieved 0-3 by the Store's own robot, but its
/// move waits for the person until 10: Inc at 13, served 13-18, home at 21, returned 21-22. The
/// person worked 6 of the 12 minutes on shift in the run: 50 %; the move waited 7 minutes, and
/// Inc stood idle for E0 from 3, when it was asked for: one late delivery of 10 minutes.
#[test]
fn a_person_off_shift_carries_nothing_until_the_shift_opens() {
    let person = "[[carrier]]\nname = \"Tech\"\nkind = \"person\"\ncount = 1\nhours = \"00:10-23:00\"";
    let r = run_local(&Fcfs, scenario(&lab(person), week(1)));
    assert_sane(&r);
    assert_eq!(starts(&r, "Inc"), [13.0]);
    let c = r.results.carriers.as_ref().expect("carriers");
    let tech = &c.kinds[0];
    assert_eq!((tech.kind.as_str(), tech.moves, tech.busy_minutes, tech.working_minutes, tech.busy_pct, tech.waited_minutes), ("person", 2, 6.0, 12.0, 50.0, 7.0));
    assert_eq!((c.late_deliveries, c.late_minutes), (1, 10.0));
}

/// A move between benches no one kind serves is a lab the manifest refuses. Met at run time
/// (here a graph whose arm was narrowed to bench A after it was built), it is not left waiting
/// for ever: the run stops and names the move.
#[test]
#[should_panic(expected = "no [[carrier]] serves every bench of a move from Store to Inc")]
fn a_move_no_unit_can_make_is_reported() {
    let (mut g, p, events) = scenario(&lab(ONE_ARM), week(1));
    g.lab.as_mut().expect("a declared lab").carriers[0].benches = Some(vec![0]);
    run_local(&Fcfs, (g, p, events));
}

/// The small example lab with an arm per bench and one person for the whole lab, round the
/// clock, under a generated week with failures: every rule finishes every experiment, and every
/// kind did work, busy a share of its minutes.
#[test]
fn under_every_rule_a_week_with_carriers_finishes() {
    let arms = ["Prep", "Incubation", "Readout"].map(|b| format!("[[carrier]]\nname = \"Arm {b}\"\nkind = \"robot\"\ncount = 1\nbenches = [\"{b}\"]\n")).concat();
    let text = format!("{arms}[[carrier]]\nname = \"Tech\"\nkind = \"person\"\ncount = 1\n{}", std::fs::read_to_string("labs/small.toml").expect("the example lab"));
    let manifest = lab_manifest::parse(&text).expect("valid lab");
    for name in simlab::scheduler::names() {
        let mut p = simlab::parameters::Parameters { total_experiments: 60, samples_max: 3, steps_max: 3, fail_rate: 0.05, scheduler_type: name.to_string(), ..crate::harness::round_the_clock() };
        // rms and dms rank recurring tasks, which a generated week has none of: they refuse it by name.
        let Ok((g, events)) = simlab::labweek::scenario(&manifest, &mut p, 11) else {
            assert!(matches!(name, "rms" | "dms"), "{name} refused the week");
            continue;
        };
        let n = events.len();
        let r = run_local(simlab::scheduler::from_name(name).as_ref(), (g, p, events));
        assert_sane(&r);
        assert_eq!(r.results.completed, n, "{name}");
        let kinds = &r.results.carriers.as_ref().expect("carriers").kinds;
        assert!(kinds.iter().all(|c| c.moves > 0 && c.busy_pct > 0.0 && c.busy_pct <= 100.0), "{name}: {kinds:?}");
    }
}

/// fcfs, but free carriers take the NEWEST takeable move first (`Session::carry`).
#[derive(Clone)]
struct Newest;

impl simlab::scheduler::Scheduler for Newest {
    fn name(&self) -> &'static str {
        "newest"
    }
    fn session(&self, _init: &simlab::scheduler::Init) -> Box<dyn simlab::scheduler::Session> {
        Box::new(Newest)
    }
}

impl simlab::scheduler::Session for Newest {
    fn carry(&self, ctx: &simlab::scheduler::CarryCtx) -> usize {
        assert!(ctx.moves.windows(2).all(|w| w[0].asked <= w[1].asked), "moves are offered oldest first");
        let free = ctx.lab.carriers.iter().filter(|u| u.free && !u.holding && u.load.is_none() && u.arrives.is_none());
        assert_eq!(free.count(), 1, "the lone unit is free when the rule is asked: {:?}", ctx.lab.carriers);
        ctx.moves.len() - 1
    }
}

/// The experiments at Inc, in start order, with their starts.
fn at_inc(r: &Ran) -> Vec<(usize, f64)> {
    r.at("Inc").iter().map(|v| (v.experiment_id, v.start)).collect()
}

/// The carrier order is the rule's (`Session::carry`). One person, at the Store, whose shift opens
/// at 00:10: E0 asks to go to Inc at 3 and E1 at 6, and both wait. At 10 the person can take
/// either, so the rule is asked. By default (the oldest, fcfs's) E0 goes: Inc at 13, served
/// 13-18; the person, free at Inc at 13, fetches E1 (empty 13-16, loaded 16-19), which waits at
/// Inc behind E0, finished inside until the person takes it out at 19: E1 starts at 19. A rule
/// that takes the newest first sends E1 at 10 instead, and the two swap places: E1 at 13, E0 at 19.
#[test]
fn the_rule_orders_the_moves_waiting_for_a_carrier() {
    let person = "[[carrier]]\nname = \"Tech\"\nkind = \"person\"\ncount = 1\nhours = \"00:10-23:00\"";
    let oldest = run_local(&Fcfs, scenario(&lab(person), week(2)));
    assert_sane(&oldest);
    assert_eq!(at_inc(&oldest), [(0, 13.0), (1, 19.0)]);
    let newest = run_local(&Newest, scenario(&lab(person), week(2)));
    assert_sane(&newest);
    assert_eq!(at_inc(&newest), [(1, 13.0), (0, 19.0)]);
}
