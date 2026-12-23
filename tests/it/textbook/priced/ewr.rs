//! ewr, experiment-weighted routing: every entry x weighs `1 / K_x`, `K_x` its experiment's prw
//! key, and the queues are served in prw's order. A ready step e goes to the candidate i of least
//! `S_i + p + p x sum over J_i of K_e / K_x`: `S_i` its start there in prw's order (the work
//! travelling there and the entries of key at most `K_e` ahead of it, any larger-key entry that
//! starts before it arrives too, never before it arrives), `J_i` the larger-key entries it would
//! precede, `p` its minutes there. Ties go to the earliest start as fcfs counts it, then the lowest
//! id. The insertion identity (the cost over `K_e` is the rise in `sum w_x C_x`) is proved on
//! hand-built queues in `scheduler/priced/ewrtests.rs`.

use super::{chain, run, timetable};

/// A hotel and two identical Multi/Short centrifuges, zero transit.
pub const TWIN: &str = r#"
[lab]
name = "twin centrifuges"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "A"
instruments = [
  { name = "Hotel", capacity = "storage", processing_time = 2.0 },
  { name = "SpinA",  capacity = "multi",  duration = "short", processing_time = 10.0 },
  { name = "SpinB",  capacity = "multi",  duration = "short", processing_time = 10.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// Equal weights and equal minutes: twelve identical experiments, one 30-minute Multi/Short step
/// each, all submitted at 0. Whenever one is routed, every entry waiting at a centrifuge is another's
/// identical step at the same progress, so every key is the routed one's: none is overtaken, and
/// the cost is the start after all the work there plus 30, which is earliest start (no transit).
/// prw routes by earliest start with the same order, so ewr's timetable is prw's. The order of
/// the queues matters here (fcfs's timetable differs), and both centrifuges are used.
#[test]
fn with_equal_weights_and_minutes_it_routes_as_earliest_start() {
    let jobs = || (0..12).map(|_| chain(0.0, &[("Multi/Short", 30.0)])).collect::<Vec<_>>();
    let (prw, fcfs) = (run("prw", TWIN, jobs()), run("fcfs", TWIN, jobs()));
    assert_ne!(timetable(&prw), timetable(&fcfs), "precondition: the queue order changes this week");
    assert!(!prw.at("SpinA").is_empty() && !prw.at("SpinB").is_empty(), "precondition: routing has a choice");
    assert_eq!(timetable(&run("ewr", TWIN, jobs())), timetable(&prw), "ewr with equal weights and minutes must route as earliest start");
}

/// Where the weights differ ewr leaves earliest start. Submits 4 apart, so each retrieval (4 min)
/// has the hotel alone, and each step is routed when retrieved:
/// - E0 (spin 60) at 4: both idle, SpinA 4-64. E1 (spin 120) at 8: SpinB 8-128.
/// - E2, E3 (spin 50 each) at 12 and 16: SpinA (start 64, then 114) beats SpinB (128), under
///   either rule; E2 and E3 have equal keys, so E3 queues behind E2.
/// - E4 (spin 10) at 24. Earliest start: SpinA at 24 + 40 + 100 = 164, SpinB at 128, so SpinB.
///   ewr: E4's key is below E2's and E3's (10 minutes left on the centrifuges against 50), so at SpinA
///   it starts at 64, ahead of both, and costs 64 + 10 + 10 x (K4/K2 + K4/K3) < 64 + 10 + 20 = 94,
///   each ratio below 1; at SpinB, 128 + 10 = 138. So SpinA, where prw's order serves it at 64.
#[test]
fn a_light_step_goes_where_it_overtakes_heavier_work() {
    let jobs = || vec![chain(0.0, &[("Multi/Short", 60.0)]), chain(4.0, &[("Multi/Short", 120.0)]), chain(8.0, &[("Multi/Short", 50.0)]), chain(12.0, &[("Multi/Short", 50.0)]), chain(20.0, &[("Multi/Short", 10.0)])];
    let prw = run("prw", TWIN, jobs());
    assert_eq!(prw.path(2)[1], "SpinA", "precondition: E2 queues on SpinA");
    assert_eq!(prw.path(3)[1], "SpinA", "precondition: E3 queues on SpinA");
    assert_eq!((prw.path(4)[1].as_str(), prw.start(4, "SpinB")), ("SpinB", 128.0), "earliest start sends E4 to SpinB");
    let ewr = run("ewr", TWIN, jobs());
    assert_eq!((ewr.path(2)[1].as_str(), ewr.path(3)[1].as_str()), ("SpinA", "SpinA"), "E2 and E3 queue on SpinA under ewr too");
    assert_eq!((ewr.path(4)[1].as_str(), ewr.start(4, "SpinA")), ("SpinA", 64.0), "ewr sends E4 to SpinA, served there at 64");
}
