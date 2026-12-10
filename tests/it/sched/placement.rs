//! The placement rules' own terms (rebuild slice 11), each pinned where the textbook suites
//! (`textbook/placement`, `textbook/basic`) cannot: a heuristic's weight, switched off, still
//! passes those, because on identical instruments they coincide with mct. Every scenario ties
//! the earliest finish of three idle instruments and lets ONE term break the tie, the control
//! (mct, which has no such term) taking the lowest id.
//!
//! Lab: bench A holds the store and LA1, LA2; bench B holds LB1, LB2; the reader is alone on C.
//! Every handler is a 10-minute Multi/Short, 1 minute between any two instruments.

use crate::harness::{chain, file, run};

const LAB: &str = r#"
[lab]
name = "two benches of two"
[transit]
within_bench = 1.0
between_benches = 1.0
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "LA1", capacity = "multi", duration = "short", processing_time = 10.0 },
  { name = "LA2", capacity = "multi", duration = "short", processing_time = 10.0 },
]
[[bench]]
name = "B"
instruments = [
  { name = "LB1", capacity = "multi", duration = "short", processing_time = 10.0 },
  { name = "LB2", capacity = "multi", duration = "short", processing_time = 10.0 },
]
[[bench]]
name = "C"
instruments = [ { name = "Reader", capacity = "single", duration = "long", processing_time = 1.0 }, { name = "Bin", capacity = "trash" } ]
"#;

/// Where the probe's liquid step ran: a long job at t=0 (it lands on LA1, the lowest id of an
/// all-idle class), then a 10-minute probe at `at`.
fn probe_on(rule: &str, long: f64, at: f64) -> String {
    let e = file(vec![chain(0.0, &[("liquid", long)]), chain(at, &[("liquid", 10.0)])]);
    let r = run(rule, LAB, &e);
    assert_eq!(r.path(0)[1], "LA1", "precondition: the long job takes the lowest id of an idle class");
    assert!(r.of(0)[1].end > at + 100.0, "precondition: the long job is still running when the probe's step is routed");
    r.path(1)[1].clone()
}

/// benchaware: LA2, LB1 and LB2 all finish at the same minute, but LA2's bench carries the long
/// job: 600 minutes over two instruments. The term moves the probe to bench B whenever the
/// bench is loaded, trend or not (the control, mct, takes LA2, the lowest id).
#[test]
fn benchaware_leaves_the_bench_that_carries_work_whatever_its_trend() {
    for at in [20.0, 300.0] {
        assert_eq!(probe_on("mct", 600.0, at), "LA2", "control: the three idle instruments tie and mct takes the lowest id (probe at {at})");
        assert_eq!(probe_on("benchaware", 600.0, at), "LB1", "benchaware: bench A has ~300 min outstanding per instrument (probe at {at})");
    }
}

/// momentum: the same tie, but only a RISING bench pays. A job that has stood on bench A for
/// longer than the window is no longer a rise, so a probe at 300 takes LA2 as mct does, while a
/// probe at 20 (the job joined 17 minutes ago) goes to bench B.
#[test]
fn momentum_penalizes_a_bench_only_while_its_load_is_rising() {
    assert_eq!(probe_on("momentum", 600.0, 20.0), "LB1", "momentum: bench A's outstanding minutes rose by 600 within the window");
    assert_eq!(probe_on("momentum", 600.0, 300.0), "LA2", "momentum: the load has been flat for over 60 min, so nothing rises and the tie goes to the lowest id");
}

/// adaptive: every handler is idle at the probe, so the start ties, but LA1 worked 30 minutes a
/// while ago and the others have not: its decayed usage sends the probe to LA2, the lowest id
/// among the instruments that have not worked (mct: LA1). The decay itself is pinned by the
/// unit tests in `priority/adaptive.rs`.
#[test]
fn adaptive_prefers_the_instrument_that_worked_less_lately() {
    let probe = |rule: &str, at: f64| {
        let r = run(rule, LAB, &file(vec![chain(0.0, &[("liquid", 30.0)]), chain(at, &[("liquid", 10.0)])]));
        assert_eq!(r.path(0)[1], "LA1", "precondition: the first job takes the lowest id");
        assert!(r.of(0)[1].end + 20.0 < at, "precondition: LA1 is idle again when the probe is routed");
        r.path(1)[1].clone()
    };
    assert_eq!(probe("mct", 100.0), "LA1", "control: the idle instruments tie and mct takes the lowest id");
    assert_eq!(probe("adaptive", 100.0), "LA2", "adaptive: LA1's 30 recent busy minutes (about 11 left after 69 min) outweigh a tie");
}

/// One bench, zero transit: a store, a liquid handler and two incubators (also the measurement pool).
const BASIC: &str = r#"
[lab]
name = "basic"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Liquid", capacity = "multi", duration = "short", processing_time = 1.0 },
  { name = "Inc1", capacity = "single", duration = "long", processing_time = 5.0 },
  { name = "Inc2", capacity = "single", duration = "long", processing_time = 5.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// balanced and shortestqueue count what is PRESENT, never what is booked ahead: E1 spends 395
/// minutes on the liquid handler before it will incubate, so when E2 reaches the incubators at 23
/// only E0 (3-453) is there. Both rules put E2 on the other incubator at once. This is the
/// textbook scenario `basic::{balanced,shortestqueue}::*_joins_the_incubator_with_no_*_present`
/// (whose precondition now excludes E2's own visit); the check here is on the choice and the start.
#[test]
fn balanced_and_shortestqueue_join_the_incubator_with_nothing_present() {
    let e = file(vec![chain(0.0, &[("incubate", 450.0)]), chain(0.0, &[("liquid", 395.0), ("incubate", 600.0)]), chain(20.0, &[("incubate", 50.0)])]);
    for rule in ["balanced", "shortestqueue"] {
        let r = run(rule, BASIC, &e);
        let (e0, e2) = (r.of(0)[1], r.of(2)[1]);
        assert_eq!((e0.start, e0.end, e2.arrive), (3.0, 453.0, 23.0), "precondition ({rule})");
        let other = if e0.instrument.as_deref() == Some("Inc1") { "Inc2" } else { "Inc1" };
        assert_eq!((e2.instrument.as_deref(), e2.start), (Some(other), 23.0), "{rule}: E2 joins {other}, which holds nothing, at once");
    }
}

/// **Property (HEFT phase 1):** the rank is the whole remaining chain, `w(i) + max (c + rank(j))`,
/// not a step's own minutes. Pinned here because the textbook scenarios admit in an order the
/// longest single step also gives; this one makes the two differ (rebuild slice 12).
///
/// **Scenario** (lab: Store, Liquid, one incubator `Inc`, zero transit): E0 holds `Inc` 3-203.
/// E1 is one 50-minute incubation (longest single step, short chain); E2 is three 30-minute
/// incubations (shorter steps, longest chain). All three arrive at 0 and wait for `Inc` together.
///
/// **By hand:** E2's first step ranks 30 + 30 + 30 plus the measurement and returns, above E1's
/// 50 plus the same tail, so when `Inc` frees at 203 HEFT serves E2, then E1. Ranking a step by
/// its own minutes serves E1 first.
#[test]
fn heft_ranks_the_longest_chain_not_the_longest_step() {
    use super::roundrobin::LAB as FLAT;
    let e = file(vec![chain(0.0, &[("incubate", 200.0)]), chain(0.0, &[("incubate", 50.0)]), chain(0.0, &[("incubate", 30.0); 3])]);
    let r = run("heft", FLAT, &e);
    let first = r.at("Inc").into_iter().find(|w| w.start >= 203.0 && w.end - w.start > 20.0).expect("a step after the blocker");
    assert_eq!(first.experiment_id, 2, "the longest chain goes first, started at {}", first.start);
}

/// Two benches of one incubator each, and a plate reader beside the incubator on bench A: all
/// Single/Long. `types` = whether the instruments say so.
fn readers_lab(types: bool) -> String {
    let t = |name: &str| if types { format!("type = \"{name}\", ") } else { String::new() };
    let long = |name: &str, kind: &str, minutes: f64| format!("{{ name = \"{name}\", capacity = \"single\", duration = \"long\", {}processing_time = {minutes:.1} }},", t(kind));
    format!(
        "[lab]\nname = \"typed\"\n[transit]\nwithin_bench = 1.0\nbetween_benches = 1.0\n\
         [[bench]]\nname = \"A\"\ninstruments = [ {{ name = \"Store\", capacity = \"single\", duration = \"short\", processing_time = 1.0 }}, {} {} ]\n\
         [[bench]]\nname = \"B\"\ninstruments = [ {} {{ name = \"Bin\", capacity = \"trash\" }} ]\n",
        long("ReadA", "Plate reader", 10.0), long("IncA", "Incubator", 10.0), long("IncB", "Incubator", 10.0),
    )
}

/// Where a 10-minute incubation goes at 20, with a 600-minute read on ReadA since the start. On an
/// untyped lab the same two steps name no type.
fn incubation_beside_a_long_read(rule: &str, types: bool) -> String {
    let step = |kind: &str, minutes: f64| {
        let mut s = serde_json::json!({ "kind": "incubate", "samples": [0], "deps": [], "duration": minutes });
        if types { s["type"] = kind.into() }
        s
    };
    let exp = |at: f64, s: serde_json::Value| serde_json::json!({ "samples": 1, "submit_time": at, "steps": [s] });
    let r = run(rule, &readers_lab(types), &file(vec![exp(0.0, step("Plate reader", 600.0)), exp(20.0, step("Incubator", 10.0))]));
    assert_eq!(r.path(0)[1], "ReadA", "precondition: the long read is on bench A");
    assert!(r.of(0)[1].end > 100.0, "precondition: it is still running when the incubation is routed");
    r.path(1)[1].clone()
}

/// benchaware and momentum: a bench's load counts only the instruments that may SERVE the step, so
/// a plate reader does not turn incubations away. By hand: IncA and IncB are idle and tie; the read
/// on bench A is 600 minutes at an instrument no incubation can use, so the tie goes to the lowest
/// id, IncA, as mct's does. Where the lab gives no types the reader IS one of the class's
/// instruments, and its load sends the incubation to bench B, as it always did.
#[test]
fn a_bench_is_loaded_only_by_instruments_that_may_serve_the_step() {
    assert_eq!(incubation_beside_a_long_read("mct", true), "IncA", "control: the tie goes to the lowest id");
    for rule in ["benchaware", "momentum"] {
        assert_eq!(incubation_beside_a_long_read(rule, true), "IncA", "{rule}: the reader is not an incubator's peer");
        assert_eq!(incubation_beside_a_long_read(rule, false), "IncB", "{rule}: with no types it is, and bench A is loaded");
    }
}
