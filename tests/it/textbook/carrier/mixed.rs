//! mixed: ewr's cost at an instrument whose hotel has a free place, car's at one without
//! (`scheduler/carrier/mixed.rs`), worked by hand. A retrieval is 3 min (2 staging + the Store's
//! 1), and storage admits by least work left.

use super::{chain, run};

/// car's lab (`car.rs`) with a hotel at the far incubator: bench A holds the Store and `Inc1`
/// (no hotel, a free queue), bench B `Inc2` with `hotel = 1` (its arm's move 0.5 min); both
/// single-plate, 20 minutes. Transit 1 min within a bench, 3 between. An arm serves bench A only;
/// one person serves both, on `shift` (empty: round the clock). Both units start at the Store.
fn lab(shift: &str) -> String {
    let lab = r#"
[lab]
name = "mixed"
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
{SHIFT}
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "storage", processing_time = 1.0 },
  { name = "Inc1", capacity = "single", duration = "long", processing_time = 20.0 },
  { name = "Bin", capacity = "trash" },
]
[[bench]]
name = "B"
instruments = [{ name = "Inc2", capacity = "single", duration = "long", processing_time = 20.0, hotel = 1 }]
"#;
    lab.replace("{SHIFT}", shift)
}

/// A one-plate experiment incubating `minutes`, submitted at `at`.
fn incubation(minutes: f64, at: f64) -> serde_json::Value {
    let mut e = chain(&[("Single/Long", minutes)]);
    e["submit_time"] = at.into();
    e
}

/// Where experiment `e` incubated, and when it started there.
fn incubated(r: &crate::harness::Run, e: usize) -> (String, f64) {
    let row = r.of(e).into_iter().find(|x| x.instrument.as_deref() != Some("Store")).expect("an incubation");
    (row.instrument.clone().unwrap_or_default(), row.start)
}

/// One instrument with a free hotel place (Inc2), one bare (Inc1). Two experiments at 0: E0
/// retrieved 0-3, E1 3-6. At 3, E0: Inc1 by car's cost, the arm at the Store reaching it now and
/// bringing it at 4: 4 + 20 = 24; Inc2 by ewr's, `g` = 3 (the person, the only unit serving both
/// benches, is free at the Store), arriving 3 + 3 = 6, nothing queued: 6 + 20 = 26. E0 goes to
/// Inc1 (4-24). At 6, E1: Inc1 is free at 24, so 24 + 20 = 44; Inc2's slot is free, `g` = 6,
/// arriving 9: 9 + 20 = 29, so E1 goes to Inc2 and starts at 9 (into the slot, the arm takes it
/// in). car prices Inc2 at 9 + 20 + 30 (only a person can make the move) = 59 > 44 and keeps E1
/// for Inc1, at 24.
///
/// The arrival is `g + τ`, not ewr's `t + τ`: with the person's shift opening at 01:00, at 6 the
/// person is first at work at 60, so Inc2 costs 60 + 3 + 20 = 83 > 44 and E1 goes to Inc1 at 24
/// (at `t + τ` it would cost 29 and go to Inc2).
#[test]
fn a_free_hotel_place_is_priced_by_ewr_and_a_bare_instrument_by_car() {
    let week = || vec![incubation(20.0, 0.0), incubation(20.0, 0.0)];
    let mixed = run("mixed", &lab(""), week());
    assert_eq!(incubated(&mixed, 0), ("Inc1".into(), 4.0), "24 against 26");
    assert_eq!(incubated(&mixed, 1), ("Inc2".into(), 9.0), "29 against 44");
    assert_eq!(incubated(&run("car", &lab(""), week()), 1), ("Inc1".into(), 24.0), "car: 59 against 44");
    let late = run("mixed", &lab("hours = \"01:00-23:00\""), week());
    assert_eq!(incubated(&late, 1), ("Inc1".into(), 24.0), "83 against 44: the person is at work at 60");
}

/// A hotel place is free while its instrument works, and a full hotel is priced as a bare
/// instrument. E0 incubates 50 min (submitted at 0), E1 20 (at 1), E2 20 (at 7), E3 20 (at 17):
/// retrieved 0-3, 3-6, 7-10, 17-20. E0 to Inc1 (4 + 50 = 54 against 6 + 50 = 56), 4-54. E1 at 6 to
/// Inc2 (9 + 20 = 29 against 54 + 20 = 74), 9-29.5. At 10, E2: Inc2 works until 29.5 but its slot
/// is free: ewr's cost, the person (at Inc2 since 9) reaching the Store at 13 and bringing it at
/// 16, Inc2 starting it at 29.5 with nothing queued: 29.5 + 20 = 49.5 against Inc1's 74, so E2
/// goes to Inc2 and waits in the slot from 16; it starts at 29.5 (the arm swaps it in with E1).
/// car would price Inc2 at 49.5 + 30 = 79.5 and send it to Inc1. At 20, E3: E2 fills Inc2's
/// hotel, so Inc2 is priced by car's cost: the person reaching the Store at 23 and bringing it at
/// 26, Inc2's planned start 20 + 9.5 (E1's rest) + 20 (E2) = 49.5, so 49.5 + 20 + 30 = 99.5;
/// Inc1 (the arm, at Inc1, bringing it at 22, Inc1 free at 54) 54 + 20 = 74. E3 goes to Inc1 at
/// 54. Had Inc2 been priced by ewr's cost, E3 (whose key is no smaller than E2's) would start
/// after E2, at 49.5: 69.5 < 74, and go to Inc2.
#[test]
fn a_full_hotel_is_priced_by_cars_cost() {
    let week = || vec![incubation(50.0, 0.0), incubation(20.0, 1.0), incubation(20.0, 7.0), incubation(20.0, 17.0)];
    let mixed = run("mixed", &lab(""), week());
    let retrieved: Vec<f64> = (0..4).map(|e| mixed.of(e)[0].start).collect();
    assert_eq!(retrieved, [0.0, 3.0, 7.0, 17.0], "retrieved in submission order");
    assert_eq!((incubated(&mixed, 0), incubated(&mixed, 1)), (("Inc1".into(), 4.0), ("Inc2".into(), 9.0)));
    let e2 = mixed.of(2).into_iter().find(|x| x.instrument.as_deref() == Some("Inc2")).map(|x| (x.arrive, x.start));
    assert_eq!(e2, Some((16.0, 29.5)), "E2 waits in Inc2's free slot");
    assert_eq!(incubated(&mixed, 3), ("Inc1".into(), 54.0), "74 against 99.5: Inc2's hotel is full");
    assert_eq!(incubated(&run("car", &lab(""), week()), 2), ("Inc1".into(), 54.0), "car: 79.5 against 74");
}
