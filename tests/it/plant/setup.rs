//! Issue #26: setup per run of items, and batches of different experiments.

use crate::harness::run;

/// A feeder that prepares media for up to 2 plates (10 min, thrown away at 24:00) and feeds a
/// plate in 20 min, keeping 06:00-24:00 and starting only what ends by then; an analyzer that
/// runs two plates of any experiments together in 60 min. (The imager is there because every lab
/// holds a Single/Long instrument; nothing here uses it.)
const LAB: &str = r#"
[lab]
name = "Setup"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "Bay"
instruments = [
  { name = "Incubator", capacity = "storage", processing_time = 1.0 },
  { name = "Feeder", capacity = "multi", duration = "short", processing_time = 20.0, hours = "06:00-24:00", finish_in_hours = true, setup = { minutes = 10.0, items = 2, until_close = true } },
  { name = "Analyzer", capacity = "multi", duration = "long", processing_time = 60.0, batch = 2 },
  { name = "Imager", capacity = "single", duration = "long", processing_time = 30.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// One plate on `kind`, submitted at `at`.
fn plate(kind: &str, at: f64) -> String {
    format!(r#"{{"samples":1,"measure":[],"submit_time":{at},"steps":[{{"kind":"{kind}","samples":[0],"deps":[]}}]}}"#)
}

fn file(plates: &[String]) -> String {
    format!(r#"{{"experiments":[{}]}}"#, plates.join(","))
}

/// Three plates at 06:00 (retrieved 360-363, 363-366, 366-369). Worked by hand: the first run
/// pays the setup (363-393), the second rides on it (393-413), the third needs a fresh one: the
/// preparation served its 2 plates (413-443). Then a plate at 23:40 (1420, retrieved by 1423):
/// the 413 preparation still has room for it, but the feed would end at 1443, past 24:00, so it
/// waits for 06:00, and pays a fresh one then, the old one thrown away at night (1800-1830).
#[test]
fn a_preparation_serves_its_items_and_dies_at_close() {
    let plates = [plate("Multi/Short", 360.0), plate("Multi/Short", 360.0), plate("Multi/Short", 360.0), plate("Multi/Short", 1420.0)];
    let r = run("fcfs", LAB, &file(&plates));
    let runs: Vec<(f64, f64)> = r.at("Feeder").iter().map(|v| (v.start, v.end)).collect();
    assert_eq!(runs, [(363.0, 393.0), (393.0, 413.0), (413.0, 443.0), (1800.0, 1830.0)]);
}

/// Three plates of three experiments at 0, retrieved at 3, 6 and 9. Worked by hand: the analyzer
/// starts the first alone at 3 (nobody else is there yet: a run does not wait to fill), so
/// 3-63; the second and third, both waiting at 63, share the next run, 63-123.
#[test]
fn a_batch_takes_plates_of_different_experiments_together() {
    let r = run("fcfs", LAB, &file(&[plate("Multi/Long", 0.0), plate("Multi/Long", 0.0), plate("Multi/Long", 0.0)]));
    let runs: Vec<(usize, f64, f64)> = r.at("Analyzer").iter().map(|v| (v.experiment_id, v.start, v.end)).collect();
    assert_eq!(runs, [(0, 3.0, 63.0), (1, 63.0, 123.0), (2, 63.0, 123.0)]);
}
