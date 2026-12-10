//! Issue #30: zones keep an experiment's storage and instruments inside its pod.

use crate::harness::run;

/// Two pods, each an incubator and an imager; imager A fails every step it starts (down 10 min
/// each time); a shared bay in no zone holds the bin.
const LAB: &str = r#"
[lab]
name = "Pods"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "Pod A"
zone = "A"
instruments = [
  { name = "Inc A", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Img A", capacity = "single", duration = "long", processing_time = 30.0 },
]
[[bench]]
name = "Pod B"
zone = "B"
instruments = [
  { name = "Inc B", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Img B", capacity = "single", duration = "long", processing_time = 30.0 },
]
[[bench]]
name = "Bay"
instruments = [{ name = "Bin", capacity = "trash" }]
"#;

fn plates(zone: &str, n: usize) -> String {
    let one = format!(r#"{{"samples":1,"measure":[],{zone}"steps":[{{"kind":"incubate","samples":[0],"deps":[]}}]}}"#);
    format!(r#"{{"experiments":[{}]}}"#, vec![one; n].join(","))
}

/// Two plates of zone A: both are stored and imaged in pod A, one after the other (retrieved
/// 0-3 and 3-6, imaged 3-33 and 33-63), while pod B stands idle. Without a zone, the second
/// goes to pod B.
#[test]
fn a_zoned_plate_stays_in_its_pod() {
    let r = run("fcfs", LAB, &plates(r#""zone":"A","#, 2));
    let used = |name: &str| r.rows.iter().filter(|v| v.instrument.as_deref() == Some(name)).count();
    assert_eq!((used("Inc A"), used("Img A"), used("Inc B"), used("Img B")), (4, 2, 0, 0));
    assert_eq!(r.at("Img A").iter().map(|v| v.start).collect::<Vec<_>>(), [3.0, 33.0]);
    let free = run("fcfs", LAB, &plates("", 2));
    assert!(free.rows.iter().any(|v| v.instrument.as_deref() == Some("Img B")));
}

/// Imager A fails every step: a plate of zone A is never carried to pod B. It waits out each
/// repair at A and is given up on after the eighth failure; a plate in no zone is imaged at B.
#[test]
fn a_down_instrument_does_not_send_its_zone_elsewhere() {
    let failing = LAB.replace(r#"{ name = "Img A", capacity = "single", duration = "long", processing_time = 30.0 }"#, r#"{ name = "Img A", capacity = "single", duration = "long", processing_time = 30.0, fail_rate = 1.0, repair = 10.0 }"#);
    let zoned = run("fcfs", &failing, &plates(r#""zone":"A","#, 1));
    assert_eq!(zoned.results.abandoned, 1);
    assert!(!zoned.rows.iter().any(|v| v.instrument.as_deref() == Some("Img B")));
    let free = run("fcfs", &failing, &plates("", 1));
    assert_eq!((free.results.abandoned, free.at("Img B").len()), (0, 1));
}

/// A zoned experiment that measures nothing needs no measuring instrument in its zone: a sample
/// stored in a cold zone with no Single/Long of its own runs (it was refused as unmeasurable).
#[test]
fn an_unmeasured_zone_needs_no_measuring_instrument() {
    let lab = LAB.replace("[[bench]]\nname = \"Bay\"", "[[bench]]\nname = \"Cold\"\nzone = \"C\"\ninstruments = [{ name = \"Fridge\", capacity = \"single\", duration = \"short\", processing_time = 1.0 }]\n[[bench]]\nname = \"Bay\"");
    let lab = lab.replace(r#"instruments = [{ name = "Bin", capacity = "trash" }]"#, r#"instruments = [{ name = "Bin", capacity = "trash" }, { name = "Feeder", capacity = "multi", duration = "short", processing_time = 5.0 }]"#);
    let file = r#"{"experiments":[{"samples":1,"measure":[],"zone":"C","steps":[{"kind":"liquid","samples":[0],"deps":[]}]}]}"#;
    let r = run("fcfs", &lab, file);
    assert_eq!((r.at("Fridge").len(), r.at("Feeder").len()), (2, 1));
}

/// A zone the lab does not have is refused by name.
#[test]
fn an_unknown_zone_is_refused() {
    let p = simlab::parameters::Parameters::default();
    let lab = lab_manifest::parse(LAB).unwrap();
    let why = simlab::protocol::scenario(&mut p.clone(), &plates(r#""zone":"C","#, 1), Some(&lab), 1).unwrap_err();
    assert!(why.contains(r#"names zone "C", and this lab's zones are A, B"#), "{why}");
}
