//! Long-lived work in a plant (issues #23-#34): items that live in storage for weeks and visit
//! instruments on a calendar. Each suite is hand-worked on a tiny declared lab through the full
//! engine (`crate::harness`), and each failed on the code before its feature.

mod batch;
mod capacity;
mod derived;
mod expiry;
mod failures;
mod operators;
mod hours;
mod release;
mod results;
mod seeds;
mod setup;
mod storage;
mod unmeasured;
mod sizing;
mod workcells;
mod zones;

/// A one-bench lab: an incubator (storage, 1 min a visit), one imager (30 min), a trash bin.
/// Transit inside the bench is 0.5 min.
pub const LAB: &str = r#"
[lab]
name = "Plant"
[transit]
within_bench = 0.5
between_benches = 0.5
[[bench]]
name = "Pod"
instruments = [
  { name = "Incubator", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Imager", capacity = "single", duration = "long", type = "Imager", processing_time = 30.0 },
  { name = "Bin", capacity = "trash" },
]
"#;
