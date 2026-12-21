//! The two questions, on weeks small enough to work out by hand. No test asserts that a lab is
//! good: each asserts what was measured, what was added and why the list ended.

use super::grow::{grow, rung, Ended, Rung};
use super::{load, Goal, Week};
use crate::parameters::Parameters;

/// Three experiments submitted together: a 100-minute incubation, then a 5-minute read. One storage
/// slot per plate and to spare; no failures.
const THREE: &str = r#"{"experiments":[
  {"name":"A","samples":1,"steps":[{"kind":"Single/Long","type":"Incubator","samples":[0],"deps":[],"duration":100}],"measure_min":5,"measure_type":"Plate reader"},
  {"name":"B","samples":1,"steps":[{"kind":"Single/Long","type":"incubator ","samples":[0],"deps":[],"duration":100}],"measure_min":5,"measure_type":"Plate reader"},
  {"name":"C","samples":1,"steps":[{"kind":"Single/Long","samples":[0],"deps":[],"duration":100}],"measure_min":5,"measure_type":"Plate reader"}]}"#;

fn params() -> Parameters {
    Parameters { fail_rate: 0.0, trash_probability: 0.0, total_experiments: 60, ..Parameters::default() }
}

fn week<'a>(params: &'a Parameters, experiments: Option<&'a str>) -> Week<'a> {
    Week { params, experiments, lab: None, seed: 7 }
}

fn ladder(w: &Week, most: usize) -> (Vec<Rung>, Ended) {
    let mut rungs = Vec::new();
    let ended = grow(w, most, |r| rungs.push(r)).unwrap();
    (rungs, ended)
}

fn held(r: &Rung) -> Vec<(&str, usize)> {
    r.kinds.iter().map(|k| (k.name.as_str(), k.instruments)).collect()
}

/// By hand: the kinds are storage, one Incubator (two spellings of it, and the step that names no
/// type needs no untyped instrument beside it), one Plate reader, and trash.
#[test]
fn the_first_lab_has_one_of_each_kind_asked_for() {
    let p = params();
    let r = rung(&week(&p, Some(THREE)), &[]).unwrap();
    assert_eq!(held(&r), [("Storage", 1), ("Incubator", 1), ("Plate reader", 1), ("Trash", 1)]);
    assert_eq!((r.instruments, r.lab.instruments().count()), (4, 4));
}

/// Each lab is the one before it and one more, of the busiest kind the week was short of: by hand
/// the 100-minute incubations make the incubator the busiest, and it is waited for, so it goes
/// first. The list ends at a lab short of nothing, and that lab was measured.
#[test]
fn each_lab_adds_one_to_the_busiest_kind_short_until_none_is_short() {
    let p = params();
    let (rungs, ended) = ladder(&week(&p, Some(THREE)), 100);
    assert_eq!(held(&rungs[1])[1], ("Incubator", 2));
    for pair in rungs.windows(2) {
        let grew: Vec<usize> = (0..pair[0].kinds.len()).filter(|&k| pair[1].kinds[k].instruments == pair[0].kinds[k].instruments + 1).collect();
        assert_eq!(grew, [pair[0].next.unwrap()]);
        assert_eq!(pair[1].instruments, pair[0].instruments + 1);
    }
    let last = rungs.last().unwrap();
    assert_eq!((ended, last.next), (Ended::NothingShort, None));
    assert!(rungs[..rungs.len() - 1].iter().all(|r| r.next.is_some() && r.figures.waiting > last.figures.waiting));
}

/// The person's limit ends it, at exactly that many instruments, though something still waited.
#[test]
fn a_limit_ends_the_list_and_says_so() {
    let p = params();
    let (rungs, ended) = ladder(&week(&p, Some(THREE)), 5);
    assert_eq!((ended, rungs.len(), rungs[1].instruments), (Ended::Limit, 2, 5));
    assert!(rungs[1].next.is_some());
    let e = grow(&week(&p, Some(THREE)), 3, |_| ()).unwrap_err();
    assert!(e.contains("need 4 instruments") && e.contains("most allowed is 3"), "{e}");
}

/// Waiting for room in storage is waiting: with one slot a storage instrument, the second
/// experiment cannot enter until the first leaves, and no other kind is ever waited for.
#[test]
fn a_full_storage_grows_storage() {
    let p = Parameters { storage_capacity: 1, ..params() };
    let r = rung(&week(&p, Some(THREE)), &[]).unwrap();
    assert_eq!(r.next, Some(0), "{:?}", r.kinds);
    let (rungs, ended) = ladder(&week(&p, Some(THREE)), 100);
    assert_eq!((ended, held(rungs.last().unwrap())[0].1 >= 3), (Ended::NothingShort, true));
}

/// A generated week asks for classes: those `class_mix` weights, with storage, the measurement's
/// Single/Long and trash.
#[test]
fn a_generated_week_grows_by_class() {
    let p = Parameters { class_mix: [0.0, 1.0, 0.0, 0.0], ..params() };
    let (rungs, _) = ladder(&week(&p, None), 8);
    let names: Vec<_> = held(&rungs[0]).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["Storage", "Single/Long", "Multi/Short", "Trash"]);
    assert_eq!(week(&p, None).goal(), Goal::TimeToResult);
}

/// On a lab on hand that names its measuring types, a generated week is measured where its run
/// measures it (#130): the sized lab asks for the Single/Short plate reader, not an untyped
/// Single/Long, and keeps the lab's name and its `measure`. Before, it asked for a Single/Long and
/// dropped both, so the sized lab measured on whatever Single/Long it held.
#[test]
fn a_sized_lab_measures_where_the_lab_on_hand_does() {
    let m = lab_manifest::parse(r#"
[lab]
name = "Core"
measure = ["Plate reader"]
[[bench]]
name = "X"
instruments = [
  { name = "Hotel", capacity = "storage" },
  { name = "Cytomat", type = "Incubator", capacity = "single", duration = "long" },
  { name = "Reader", type = "Plate reader", capacity = "single", duration = "short", processing_time = 3 },
  { name = "Handler", capacity = "multi", duration = "short" },
  { name = "Bin", capacity = "trash" },
]
"#).unwrap();
    let p = Parameters { class_mix: [0.0, 1.0, 0.0, 0.0], total_experiments: 12, ..params() };
    let r = rung(&Week { lab: Some(&m), ..week(&p, None) }, &[]).unwrap();
    let names: Vec<_> = held(&r).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["Storage", "Plate reader", "Multi/Short", "Trash"]);
    assert_eq!((r.lab.lab.name.as_deref(), r.lab.lab.measure.clone()), (Some("Core"), Some(vec!["Plate reader".to_string()])));
}

/// The lab on hand lends its times and its transit; benches are the parameters' size, which a lab
/// on hand sets on the command line (`graph::lab::apply`).
#[test]
fn a_lab_on_hand_times_the_instruments_of_its_kinds() {
    let m = lab_manifest::parse(r#"
[transit]
within_bench = 1.5
between_benches = 9.0
[[bench]]
name = "X"
instruments = [
  { name = "Hotel", capacity = "storage", processing_time = 2 },
  { name = "Cytomat", type = "Incubator", capacity = "single", duration = "long", processing_time = 44 },
]
"#).unwrap();
    let p = Parameters { ipb_num: 2, ..params() };
    let r = rung(&Week { lab: Some(&m), ..week(&p, Some(THREE)) }, &[1, 2, 1, 1]).unwrap();
    let timed: Vec<_> = r.lab.instruments().filter(|(_, i)| i.processing_time.is_some()).map(|(_, i)| i.name.as_str()).collect();
    assert_eq!(timed, ["Storage 1", "Incubator 1", "Incubator 2"]);
    assert_eq!((r.lab.benches.len(), &r.lab.transit), (3, &m.transit), "5 instruments, 2 to a bench");
}

/// Four times the count is four times the experiments, a quarter a quarter; the work is the file's.
#[test]
fn the_counts_are_scaled_and_the_lab_is_not() {
    let p = params();
    let counted = THREE.replace("\"name\":", "\"count\":8,\"name\":");
    for (m, n) in [(0.25, 6), (1.0, 24), (4.0, 96)] {
        assert_eq!(load::point(&week(&p, Some(&counted)), m).unwrap().figures.experiments, n);
    }
    assert_eq!(load::point(&week(&p, None), 2.0).unwrap().figures.experiments, 120);
}

/// A week laid out by hand: A at minute 0, B at 100, C at 200, none counted. By hand: twice is
/// each twice at its own minute; half is round(1.5) = 2 of the three, ranks r with
/// floor(2(r+1)/3) > floor(2r/3), so B and C. With A counted 8 instead, beside B and C timed:
/// twice is 16 + 4 = 20; half is 4 counted and round(0.5 x 2) = 1 timed (rank 1, C), 5.
#[test]
fn a_timed_week_is_scaled_at_its_own_minutes() {
    let p = params();
    let timed = THREE.replace(r#""name":"B""#, r#""submit_time":100,"name":"B""#).replace(r#""name":"C""#, r#""submit_time":200,"name":"C""#);
    let minutes = |m| {
        let file = crate::protocol::parse(&load::scaled(&timed, m).unwrap()).unwrap();
        let mut at: Vec<f64> = file.experiments.iter().map(|e| e.submit_time).collect();
        at.sort_by(f64::total_cmp);
        at
    };
    assert_eq!((minutes(2.0), minutes(0.5)), (vec![0.0, 0.0, 100.0, 100.0, 200.0, 200.0], vec![100.0, 200.0]));
    assert_eq!(load::point(&week(&p, Some(&timed)), 2.0).unwrap().figures.experiments, 6);
    let mixed = timed.replace(r#""name":"A""#, r#""count":8,"name":"A""#);
    for (m, n) in [(2.0, 20), (0.5, 5)] {
        assert_eq!(load::point(&week(&p, Some(&mixed)), m).unwrap().figures.experiments, n);
    }
}

/// One experiment is a question of throughput; several, of time to result.
#[test]
fn the_dial_follows_how_many_experiments_there_are() {
    let p = params();
    let one = r#"{"experiments":[{"count":9,"samples":1,"steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}]}"#;
    assert_eq!((week(&p, Some(one)).goal(), week(&p, Some(THREE)).goal()), (Goal::Throughput, Goal::TimeToResult));
}

/// A week right at the visit ceiling (10 experiments x 1 000 plates x 1 000 steps at their
/// maxima, though each draws 1 plate and 2 steps): every larger count is past it. Before the
/// review fix `--load` and `--load --until` failed outright on the first such count; now each
/// stops there, keeps the rows it measured and says why (issue #62).
#[test]
fn a_count_past_a_ceiling_ends_the_load_and_the_search_instead_of_failing_them() {
    use crate::distributions::TimingDistribution;
    let p = Parameters {
        total_experiments: 10, samples_max: 1_000, samples_distribution: Some(TimingDistribution::constant(1.0)),
        steps_min: 2, steps_max: 1_000, steps_distribution: Some(TimingDistribution::constant(2.0)), ..params()
    };
    assert_eq!(10 * 1_000 * 1_000, crate::parameters::MOST_VISITS, "precondition: the week sits on the ceiling");
    let loads = load::points(&week(&p, None)).unwrap();
    assert_eq!(loads.points.iter().map(|p| p.multiple).collect::<Vec<_>>(), [0.25, 0.5, 0.75, 1.0]);
    assert!(loads.stopped.as_deref().is_some_and(|w| w.contains("1.25 times") && w.contains("the most is")), "{loads:?}");
    let found = super::capacity::search(&week(&p, None), super::Stop::OnTime(0.0)).unwrap();
    assert_eq!((found.capped, found.most.map(|m| m.multiple)), (true, Some(1.0)));
    assert!(found.stopped.is_some_and(|w| w.contains("2 times")));
}

/// One plate per experiment, held 10 080 minutes by an Incubator, then a 5-minute read, on the lab
/// of one of each kind (so ONE Incubator). By hand: at one experiment no plate waits for an
/// instrument another holds, so no type is short, and the Incubator, busy 10 080 minutes of a span
/// little longer while the reader is busy 5, is the busiest. At four times, four experiments
/// arrive inside the 10 080-minute week, so each after the first arrives while the one Incubator
/// still holds an earlier plate: it waits with every Incubator occupied, so the Incubator is
/// short, and it is still the busiest.
#[test]
fn a_load_names_its_busiest_type_and_the_types_it_was_short_of() {
    let p = params();
    let long = r#"{"experiments":[{"name":"A","count":1,"samples":1,"steps":[{"kind":"Single/Long","type":"Incubator","samples":[0],"deps":[],"duration":10080}],"measure_min":5,"measure_type":"Plate reader"}]}"#;
    let lab = rung(&week(&p, Some(long)), &[]).unwrap().lab;
    let on = Week { lab: Some(&lab), ..week(&p, Some(long)) };
    let read = |m| {
        let pt = load::point(&on, m).unwrap();
        let short: Vec<String> = pt.short.iter().map(|b| b.name.clone()).collect();
        (pt.figures.experiments, pt.busiest.map(|b| b.name), short)
    };
    assert_eq!(read(1.0), (1, Some("Incubator".into()), vec![]));
    let (n, busiest, short) = read(4.0);
    assert_eq!((n, busiest, short.first().map(String::as_str)), (4, Some("Incubator".into()), Some("Incubator")));
}

/// The window every layer names: 10 080 minutes is "a week"; 20 160 is 14.0 days, not a week. The
/// note on entries at a fixed minute counts them (A at 0 and B at 100; C is counted), and a
/// counted week has none.
#[test]
fn the_window_and_the_timed_note_are_said_once_for_every_layer() {
    let (p, two) = (params(), Parameters { sim_duration: Some(20_160.0), ..params() });
    assert_eq!((load::window(&week(&p, None)), load::window(&week(&two, None))), ("a week".to_string(), "in 14.0 days".to_string()));
    let timed = THREE.replace(r#""name":"B""#, r#""submit_time":100,"name":"B""#).replace(r#""name":"C""#, r#""count":3,"name":"C""#);
    let note = load::timed_note(&week(&p, Some(&timed))).unwrap();
    assert!(note.starts_with("2 entries at a fixed submit_time were scaled by repeating them at their own minutes"), "{note}");
    assert_eq!(load::timed_note(&week(&p, Some(&THREE.replace("\"name\":", "\"count\":2,\"name\":")))), None);
    assert_eq!(load::timed_note(&week(&p, None)), None);
}
