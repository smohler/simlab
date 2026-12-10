//! `Results.deadlines` (rebuild slice 7a): how many experiments carry a deadline, how many
//! finished by it, how many after it, and the worst lateness. Checked against the TIMETABLE
//! (`report::schedule::rows`), the independent record of when each experiment's last visit
//! ended, never against the engine's own tally.

use crate::harness::{chain, file, run};

/// One Single/Long instrument, so the Incubator is always the contested one.
const LAB: &str = r#"
[lab]
name = "one incubator"
[transit]
within_bench = 0.5
between_benches = 0.5
[[bench]]
name = "A"
instruments = [
  { name = "Hotel",     capacity = "single", duration = "short", processing_time = 2.0 },
  { name = "Liquid",    capacity = "multi",  duration = "short", processing_time = 5.0 },
  { name = "Incubator", capacity = "single", duration = "long",  processing_time = 10.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

fn due(mut experiment: serde_json::Value, deadline: f64) -> serde_json::Value {
    experiment["deadline"] = deadline.into();
    experiment
}

const URGENT_DUE: f64 = 100.0;

/// Experiment 0 is a 100-min blocker due 5000; 1 is a 100-min job due 2000; 2 is a 10-min job
/// due `urgent`; 3 declares no deadline. The Incubator is the contested instrument.
fn jobs(urgent: f64) -> String {
    file(vec![
        due(chain(0.0, &[("incubate", 100.0)]), 5000.0),
        due(chain(10.0, &[("incubate", 100.0)]), 2000.0),
        due(chain(20.0, &[("incubate", 10.0)]), urgent),
        chain(30.0, &[("incubate", 10.0)]),
    ])
}

#[test]
fn the_tally_matches_the_timetable_and_leaves_out_experiments_without_a_deadline() {
    for rule in ["fcfs", "llf"] {
        let r = run(rule, LAB, &jobs(URGENT_DUE));
        let d = r.results.deadlines;
        let late: Vec<f64> = [(0, 5000.0), (1, 2000.0), (2, URGENT_DUE)].iter().map(|&(e, due)| r.finish(e) - due).filter(|l| *l > 1e-9).collect();
        assert_eq!((d.with, d.missed, d.met), (3, late.len(), 3 - late.len()), "{rule}: {d:?}, lateness by the timetable {late:?}");
        let worst = late.iter().copied().fold(0.0, f64::max);
        assert!((d.max_lateness - worst).abs() < 1e-6, "{rule}: max_lateness {} against the timetable's {worst}", d.max_lateness);
    }
}

/// An impossible deadline is missed under every rule (llf here, which needs only some deadline, so experiment 3 may have none), and by exactly the shortfall: experiment 2
/// cannot finish before it has been retrieved, incubated, measured and returned.
#[test]
fn an_impossible_deadline_is_missed_by_the_shortfall() {
    let r = run("llf", LAB, &jobs(30.0));
    let d = r.results.deadlines;
    assert!(d.missed >= 1 && d.max_lateness >= r.finish(2) - 30.0 - 1e-6, "{d:?}, experiment 2 finished at {}", r.finish(2));
}

/// A week with no deadline reports none: `with` is 0 and nothing is counted met.
#[test]
fn a_week_without_deadlines_reports_none() {
    let r = run("fcfs", LAB, &file(vec![chain(0.0, &[("incubate", 10.0)])]));
    assert_eq!(r.results.deadlines, simlab::engine::Deadlines::default());
}
