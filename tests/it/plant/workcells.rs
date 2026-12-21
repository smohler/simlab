//! Workcells (`[[zone]] copies, batches`): a zone built as copies of its benches, an experiment
//! of the zone placed in ONE copy by the run's rule and kept there, and at most `batches` in
//! progress in one copy. Each worked by hand on a tiny declared lab through the full engine.
//! Every test here failed before workcells: the manifest refused `[[zone]]` as an unknown field.

use crate::harness::{run, Run};

/// One cell: a hotel (storage, 1 min a visit; a retrieval adds 2 min of staging, so 3), a
/// liquid handler (10 min), a reader (30 min); a bay in no zone holds the bin. No transit.
/// `{table}` is the `[[zone]]` table under test.
const LAB: &str = r#"
[lab]
name = "Cells"
[transit]
within_bench = 0.0
between_benches = 0.0
{table}
[[bench]]
name = "Cell"
zone = "cell"
instruments = [
  { name = "Hotel", capacity = "storage", processing_time = 1.0 },
  { name = "Handler", capacity = "multi", duration = "long", processing_time = 10.0 },
  { name = "Reader", capacity = "single", duration = "short", processing_time = 30.0 },
]
[[bench]]
name = "Bay"
instruments = [{ name = "Bin", capacity = "trash" }]
"#;

/// The lab with `table` as its `[[zone]]` table.
fn lab(table: &str) -> String {
    LAB.replace("{table}", table)
}

/// One plate of zone `cell` submitted at each of `at`: the handler (its own 10 min, or
/// `minutes` when given), then the reader measures it. Alone, a plate is retrieved 0-3,
/// handled 3-13, read 13-43 and returned 43-44.
fn plates(at: &[(f64, Option<f64>)]) -> String {
    let one = |(t, m): &(f64, Option<f64>)| {
        let d = m.map_or(String::new(), |m| format!(r#","duration":{m}"#));
        format!(r#"{{"samples":1,"zone":"cell","submit_time":{t},"measure_kind":"Single/Short","steps":[{{"kind":"Multi/Long","samples":[0],"deps":[]{d}}}]}}"#)
    };
    format!(r#"{{"experiments":[{}]}}"#, at.iter().map(one).collect::<Vec<_>>().join(","))
}

fn together(n: usize) -> String {
    plates(&vec![(0.0, None); n])
}

/// The copy experiment `e` ran in, from its instruments' names, after checking every visit
/// (storage included) was in that one copy.
fn copy_of(r: &Run, e: usize) -> char {
    let path: Vec<String> = r.path(e).into_iter().filter(|n| n != "Bin").collect();
    let copy = path[0].chars().last().unwrap();
    assert!(path.iter().all(|n| n.ends_with(copy)), "experiment {e} left its copy: {path:?}");
    copy
}

/// When `e` was in progress: its first start to its last end.
fn span(r: &Run, e: usize) -> (f64, f64) {
    (r.of(e)[0].start, r.finish(e))
}

/// `batches = 1`, two copies, four plates at 0. Plate 0 is placed first: both copies are idle,
/// both handlers are reached at 3 (the retrieval), so fcfs's earliest start ties and goes to the
/// lowest node, copy 1. Plate 1 may only go to copy 2 (copy 1 holds one). Plates 2 and 3 wait at
/// the gate until both leave at 44, then go 2 to copy 1 (a tie again) and 3 to copy 2; each runs
/// 44-88. On the timetable no copy ever holds two plates in progress.
#[test]
fn one_batch_per_copy_never_overlaps_in_a_copy() {
    let r = run("fcfs", &lab("[[zone]]\nname = \"cell\"\ncopies = 2\nbatches = 1"), &together(4));
    let copies: Vec<char> = (0..4).map(|e| copy_of(&r, e)).collect();
    assert_eq!(copies, ['1', '2', '1', '2']);
    assert_eq!((0..4).map(|e| span(&r, e)).collect::<Vec<_>>(), [(0.0, 44.0), (0.0, 44.0), (44.0, 88.0), (44.0, 88.0)]);
    for (a, b) in [(0, 2), (1, 3)] {
        assert!(span(&r, a).1 <= span(&r, b).0, "two plates in progress in one copy at once");
    }
}

/// No batch limit, two copies, two plates at 0: plate 0 ties to copy 1 as above. For plate 1,
/// copy 1's hotel is already retrieving plate 0 (0-3), so its handler is reached at 6, copy 2's at
/// 3: fcfs's earliest start sends it to copy 2. Each copy takes one, and each runs 0-44.
#[test]
fn two_copies_each_take_one_of_two_arriving_together() {
    let r = run("fcfs", &lab("[[zone]]\nname = \"cell\"\ncopies = 2"), &together(2));
    assert_eq!((copy_of(&r, 0), copy_of(&r, 1)), ('1', '2'));
    assert_eq!((span(&r, 0), span(&r, 1)), ((0.0, 44.0), (0.0, 44.0)));
}

/// No batch limit, four plates at 0: 0 to copy 1, 1 to copy 2 (above); plate 2 sees both hotels
/// one retrieval deep (handlers reached at 6) and ties to copy 1; plate 3 sees copy 1's hotel two
/// deep (9) and copy 2's one (6), so copy 2. Every visit of each, its storage included, is in its
/// copy, and with no limit copy 1 holds plates 0 and 2 at once: 2 is retrieved 3-6, waits for
/// the handler until 13 (it never runs two experiments together) and is read 43-73.
#[test]
fn every_visit_stays_in_the_copy_it_was_placed_in() {
    let r = run("fcfs", &lab("[[zone]]\nname = \"cell\"\ncopies = 2"), &together(4));
    assert_eq!((0..4).map(|e| copy_of(&r, e)).collect::<Vec<_>>(), ['1', '2', '1', '2']);
    assert_eq!(r.at("Handler 1").iter().map(|v| (v.experiment_id, v.start)).collect::<Vec<_>>(), [(0, 3.0), (2, 13.0)]);
    assert_eq!(r.start(2, "Reader 1"), 43.0);
}

/// `batches = 1` and one copy hold the gate, head of line: plate 1 waits until plate 0 leaves at
/// 44 and is retrieved 44-47. A plate of no zone submitted at 1 is behind it in the line, so it
/// waits too though storage has room, and is retrieved after plate 1, 47-50.
#[test]
fn a_full_copy_holds_the_gate_head_of_line() {
    let free = r#"{"samples":1,"submit_time":1,"measure_kind":"Single/Short","steps":[{"kind":"Multi/Long","samples":[0],"deps":[]}]}"#;
    let file = plates(&[(0.0, None), (0.0, None)]).replace("]}]}]}", &format!("]}}]}},{free}]}}"));
    let r = run("fcfs", &lab("[[zone]]\nname = \"cell\"\nbatches = 1"), &file);
    assert_eq!(span(&r, 0), (0.0, 44.0));
    assert_eq!(r.at("Hotel").iter().map(|v| (v.experiment_id, v.start)).filter(|v| v.0 > 0).take(2).collect::<Vec<_>>(), [(1, 44.0), (2, 47.0)]);
}

/// A table of one copy and no limit is a plain zone: the timetable is the one with no table.
#[test]
fn a_plain_table_gives_the_timetable_of_no_table() {
    let file = plates(&[(0.0, None), (0.0, None), (5.0, Some(4.0)), (20.0, None)]);
    let rows = |table: &str| {
        let r = run("fcfs", &lab(table), &file);
        r.rows.iter().map(|v| (v.experiment_id, v.instrument.clone(), v.start, v.end)).collect::<Vec<_>>()
    };
    let none = rows("");
    assert_eq!(rows("[[zone]]\nname = \"cell\""), none);
    assert_eq!(rows("[[zone]]\nname = \"cell\"\ncopies = 1"), none);
}

/// The outcome records the copy each experiment was placed in, the one every visit of it was in
/// (`copy_of` reads it off the instruments' names): 1, 2, 1, 2 as above. A plate of no zone has none.
#[test]
fn each_outcome_records_the_copy_it_ran_in() {
    let free = r#"{"samples":1,"submit_time":1,"measure_kind":"Single/Short","steps":[{"kind":"Multi/Long","samples":[0],"deps":[]}]}"#;
    let file = together(4).replace("]}]}]}", &format!("]}}]}},{free}]}}"));
    let r = run("fcfs", &lab("[[zone]]\nname = \"cell\"\ncopies = 2"), &file);
    let recorded = |e: usize| r.results.experiments.iter().find(|o| o.path.experiment_id == e).unwrap().copy;
    for e in 0..4 {
        assert_eq!(recorded(e).map(|k| char::from_digit(k.into(), 10).unwrap()), Some(copy_of(&r, e)), "experiment {e}");
    }
    assert_eq!(recorded(4), None);
}

/// The copy is the RULE's routing decision, on the queues as they stand. Plate 0 (handler 100
/// min) ties to copy 1 at 0; plate 1 (handler 5) goes to copy 2 (copy 1's hotel is busy); plate 1
/// leaves copy 2 at 3 + 5 + 30 + 1 = 39. Plate 2 arrives at 50: copy 1's handler is busy until
/// 103 (start 103), copy 2's is idle (reached at 53). fcfs's earliest-start router picks copy 2;
/// a fixed rotation or the lowest copy would have said copy 1.
#[test]
fn the_rules_router_picks_the_idle_copy_over_the_busy_one() {
    let file = plates(&[(0.0, Some(100.0)), (0.0, Some(5.0)), (50.0, None)]);
    let r = run("fcfs", &lab("[[zone]]\nname = \"cell\"\ncopies = 2"), &file);
    assert_eq!((copy_of(&r, 0), copy_of(&r, 1)), ('1', '2'));
    assert_eq!(r.finish(1), 39.0);
    assert_eq!(copy_of(&r, 2), '2');
    assert_eq!(r.start(2, "Handler 2"), 53.0);
}

/// The same scenario under `random`, whose router is uniform over the candidates: plate 2's two
/// candidates (one handler per copy) are equally likely, so over 16 seeds it is placed in the
/// busy copy too (all 16 in copy 2 has probability 2^-16), where fcfs never places it.
#[test]
fn a_uniform_router_places_in_either_copy() {
    let file = plates(&[(0.0, Some(100.0)), (0.0, Some(5.0)), (50.0, None)]);
    let lab = lab("[[zone]]\nname = \"cell\"\ncopies = 2");
    let placed: Vec<char> = (0..16).map(|seed| copy_of(&crate::harness::run_with("random", &lab, &file, seed, |_, _| {}), 2)).collect();
    assert!(placed.contains(&'1') && placed.contains(&'2'), "{placed:?}");
}

/// A zone built more than once whose copies hold nothing an experiment of it uses is refused by
/// name: there is no instrument to route it to.
#[test]
fn a_zone_whose_copies_hold_nothing_used_is_refused() {
    let only_washer = lab("[[zone]]\nname = \"cell\"\ncopies = 2").replace(
        "  { name = \"Hotel\", capacity = \"storage\", processing_time = 1.0 },\n  { name = \"Handler\", capacity = \"multi\", duration = \"long\", processing_time = 10.0 },\n  { name = \"Reader\", capacity = \"single\", duration = \"short\", processing_time = 30.0 },\n",
        "  { name = \"Washer\", capacity = \"single\", duration = \"long\", processing_time = 10.0 },\n",
    ).replace("instruments = [{ name = \"Bin\", capacity = \"trash\" }]", "instruments = [{ name = \"Bin\", capacity = \"trash\" }, { name = \"Hotel\", capacity = \"storage\" }, { name = \"Handler\", capacity = \"multi\", duration = \"long\" }, { name = \"Reader\", capacity = \"single\", duration = \"short\" }]");
    let m = lab_manifest::parse(&only_washer).unwrap();
    let why = simlab::protocol::scenario(&mut simlab::parameters::Parameters::default(), &together(1), Some(&m), 1).unwrap_err();
    assert!(why.contains("names zone \"cell\", whose copies hold no instrument it uses"), "{why}");
}
