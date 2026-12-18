//! car: carrier-aware routing and storage placement (`scheduler/carrier/car.rs`, `place.rs`).

use super::{chain, run};

/// Bench A: the Store and `Inc1`; bench B: `Inc2`; both incubators single-plate, `{D}` minutes.
/// Transit 1 min within a bench, 3 between. An arm serves bench A only; one person serves both.
/// Both units start at the Store.
fn arm_or_person(minutes: f64) -> String {
    let lab = r#"
[lab]
name = "car"
[transit]
within_bench = 1.0
between_benches = 3.0
[[carrier]]
name = "Arm"
kind = "robot"
count = 1
benches = ["A"]
[[carrier]]
name = "Tech"
kind = "person"
count = 1
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Inc1", capacity = "single", duration = "long", processing_time = {D} },
  { name = "Bin", capacity = "trash" },
]
[[bench]]
name = "B"
instruments = [{ name = "Inc2", capacity = "single", duration = "long", processing_time = {D} }]
"#;
    lab.replace("{D}", &format!("{minutes:?}"))
}

/// Where experiment `e` incubated, and when it started there.
fn incubated(r: &crate::harness::Run, e: usize) -> (String, f64) {
    let row = r.of(e).into_iter().find(|x| x.instrument.as_deref() != Some("Store")).expect("an incubation");
    (row.instrument.clone().unwrap_or_default(), row.start)
}

/// A move only a person can make is avoided when the arm's alternative finishes no more than 30
/// minutes later. Two experiments at 0, each one incubation of `D` minutes: E0 retrieved 0-3, E1
/// 3-6. E0 goes to Inc1 under both rules (the arm brings it at 4). At 6, E1: on Inc1 it would
/// start when E0 ends, 4 + D; on Inc2 at 9 (the person, at the Store, carries it 6-9), but only a
/// person can make that move. Earliest start (srtf) sends E1 to Inc2 at 9 whatever D is. car
/// prices Inc1 at 4 + 2D and Inc2 at 9 + D + 30: with D = 20, 44 against 59, so E1 waits for Inc1
/// (starting at 24, 15 minutes later than on Inc2); with D = 40, 84 against 79, so it goes to Inc2.
#[test]
fn a_move_only_a_person_can_make_costs_thirty_minutes() {
    let week = || vec![chain(&[("incubate", 0.0)]); 2];
    let (short, long) = (arm_or_person(20.0), arm_or_person(40.0));
    assert_eq!(incubated(&run("srtf", &short, week()), 1), ("Inc2".into(), 9.0), "earliest start");
    assert_eq!(incubated(&run("car", &short, week()), 0), ("Inc1".into(), 4.0));
    assert_eq!(incubated(&run("car", &short, week()), 1), ("Inc1".into(), 24.0), "the arm's alternative, 15 later");
    assert_eq!(incubated(&run("car", &long, week()), 1), ("Inc2".into(), 9.0), "35 later is too late");
}

/// Two benches, each with its own Store: bench A has a `Reader`, bench B an `Incubator` (both
/// single-plate, typed). E0 needs the Incubator, E1 the Reader. car stores each experiment on the
/// bench with its type: E0 in StoreB, E1 in StoreA (the other bench lacks the step's type: 60 more).
/// Earliest start stores both in StoreA, the lower node, both Stores being free.
const TWO_BENCHES: &str = r#"
[lab]
name = "place"
[transit]
within_bench = 1.0
between_benches = 3.0
[[carrier]]
name = "Tech"
kind = "person"
count = 1
[[bench]]
name = "A"
instruments = [
  { name = "StoreA", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Reader", type = "Reader", capacity = "single", duration = "long", processing_time = 5.0 },
  { name = "Bin", capacity = "trash" },
]
[[bench]]
name = "B"
instruments = [
  { name = "StoreB", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Incubator", type = "Incubator", capacity = "single", duration = "long", processing_time = 5.0 },
]
"#;

fn typed() -> Vec<serde_json::Value> {
    ["Incubator", "Reader"]
        .map(|t| {
            let mut e = chain(&[("incubate", 0.0)]);
            e["steps"][0]["type"] = t.into();
            e
        })
        .to_vec()
}

/// The Store each experiment was retrieved from.
fn stored(r: &crate::harness::Run, e: usize) -> String {
    r.of(e)[0].instrument.clone().unwrap_or_default()
}

#[test]
fn placement_keeps_an_experiment_on_a_bench_with_its_types() {
    let car = run("car", TWO_BENCHES, typed());
    assert_eq!((stored(&car, 0), stored(&car, 1)), ("StoreB".into(), "StoreA".into()));
    let srtf = run("srtf", TWO_BENCHES, typed());
    assert_eq!(stored(&srtf, 0), "StoreA", "earliest start: the lower Store");
    let bare = TWO_BENCHES.replace("[[carrier]]\nname = \"Tech\"\nkind = \"person\"\ncount = 1\n", "");
    assert!(!bare.contains("[[carrier]]"), "the same lab without carriers");
    let without = run("car", &bare, typed());
    assert_eq!((stored(&without, 0), stored(&without, 1)), ("StoreB".into(), "StoreA".into()), "placement needs no carrier");
}

/// Without carriers a move takes its transit, no move is a person's and nobody waits for a shift,
/// so car routes by earliest FINISH. One bench, zero transit: `Fast` (5 min) and `Slow` (30 min).
/// E0 and E1 at 0 (retrieved 0-3 and 3-6): E0 goes to Fast at 3 (finish 8, against 33). At 6 E1
/// would start on Slow now and finish at 36, or on Fast at 8 and finish at 13: car waits for Fast;
/// earliest start takes Slow.
#[test]
fn without_carriers_car_routes_by_earliest_finish() {
    let lab = r#"
[lab]
name = "finish"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Fast", capacity = "single", duration = "long", processing_time = 5.0 },
  { name = "Slow", capacity = "single", duration = "long", processing_time = 30.0 },
  { name = "Bin", capacity = "trash" },
]
"#;
    let week = || vec![chain(&[("incubate", 0.0)]); 2];
    assert_eq!(incubated(&run("car", lab, week()), 1), ("Fast".into(), 8.0));
    assert_eq!(incubated(&run("srtf", lab, week()), 1), ("Slow".into(), 6.0));
}
