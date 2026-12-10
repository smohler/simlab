//! Issue #28: operators load and unload attended instruments, in their hours.

use crate::harness::run;

/// Two analyzers, each 60 min with 5 min of attended load and 5 of unload, and ONE operator on
/// 06:00-24:00. The lab itself runs round the clock. Transit is 0.
const LAB: &str = r#"
[lab]
name = "Crew"
[transit]
within_bench = 0.0
between_benches = 0.0
[operators]
count = 1
hours = "06:00-24:00"
[[bench]]
name = "Bay"
instruments = [
  { name = "Incubator", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Analyzer A", capacity = "multi", duration = "long", processing_time = 60.0, load = 5.0, unload = 5.0 },
  { name = "Analyzer B", capacity = "multi", duration = "long", processing_time = 60.0, load = 5.0, unload = 5.0 },
  { name = "Imager", capacity = "single", duration = "long", processing_time = 30.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

fn plates(at: &[f64]) -> String {
    let one = |t: &f64| format!(r#"{{"samples":1,"measure":[],"submit_time":{t},"steps":[{{"kind":"liquidslow","samples":[0],"deps":[]}}]}}"#);
    format!(r#"{{"experiments":[{}]}}"#, at.iter().map(one).collect::<Vec<_>>().join(","))
}

/// A plate at 23:00, retrieved by 1383: loaded at once (the operator is on until 24:00), its run
/// ends at 1448, after 24:00, so it is unloaded at 06:00 (1800-1805): the analyzer holds it
/// all night, and its visit runs 1383-1805.
#[test]
fn a_run_ending_at_night_is_unloaded_in_the_morning() {
    let r = run("fcfs", LAB, &plates(&[1380.0]));
    let v = &r.at("Analyzer A")[0];
    assert_eq!((v.start, v.end), (1383.0, 1805.0));
    let crew = r.results.operators.expect("the lab states operators");
    assert_eq!((crew.count, crew.busy_minutes, crew.waits), (1, 10.0, 1));
}

/// Two plates at 06:00, retrieved at 363 and 366. Worked by hand: A loads at 363 (the operator
/// busy to 368) and ends its run at 428; B's plate waits for the operator and loads at 368, its
/// run ending at 433. A is unloaded 428-433, B, waiting for the operator, 433-438.
#[test]
fn one_operator_serves_one_hand_off_at_a_time() {
    let r = run("fcfs", LAB, &plates(&[360.0, 360.0]));
    let span = |name: &str| r.at(name).iter().map(|v| (v.start, v.end)).collect::<Vec<_>>();
    assert_eq!((span("Analyzer A"), span("Analyzer B")), (vec![(363.0, 433.0)], vec![(368.0, 438.0)]));
    assert_eq!(r.results.operators.unwrap().waits, 2);
}
