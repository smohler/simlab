//! What the textbook suites assume about the harness, checked under a rule-independent
//! scenario: one experiment, nothing to choose, so every rule must produce the same walk.

use crate::harness::{chain, file, run};

const LAB: &str = r#"
[lab]
name = "one of each"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "A"
instruments = [
  { name = "Store",  capacity = "storage", processing_time = 2.0 },
  { name = "Centrifuge", capacity = "multi",  duration = "short", processing_time = 10.0 },
  { name = "Imager", capacity = "single", duration = "long",  processing_time = 5.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// A declared duration is honoured literally, an undeclared one takes the instrument's own
/// time, and the walk is retrieve, the steps, measurement, return.
#[test]
fn a_lone_experiment_walks_its_declared_chain() {
    let r = run("fcfs", LAB, &file(vec![chain(0.0, &[("Multi/Short", 30.0), ("Multi/Short", 0.0)])]));
    assert_eq!(r.path(0), ["Store", "Centrifuge", "Centrifuge", "Imager", "Store"]);
    let spin = r.at("Centrifuge");
    assert_eq!(spin[0].end - spin[0].start, 30.0);
    assert_eq!(spin[1].end - spin[1].start, 10.0);
}

/// Ids follow arrival order, ties in file order.
#[test]
fn ids_follow_arrival_order() {
    let r = run("fcfs", LAB, &file(vec![chain(50.0, &[("Multi/Short", 1.0)]), chain(0.0, &[("Multi/Short", 1.0)])]));
    assert!(r.start(0, "Centrifuge") < r.start(1, "Centrifuge"));
}
