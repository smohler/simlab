//! Placement (routing) rules: mct, heft (with critical merged into it, Q9), lookahead,
//! adaptive, benchaware, momentum. Per Q1, a routing rule picks WHICH instrument's queue a
//! ready step joins; heft also orders the queue. Their behaviour can only show on a
//! heterogeneous lab — a slow and a fast instrument of one class, unequal transit, the same
//! lab with the file order swapped — so every lab here is declared, with constant
//! `processing_time` and explicit `[transit]`, and a step whose instrument time must decide
//! OMITS `duration` (a declared duration overrides the instrument's own time).
//!
//! Measurement is placed at random among Single/Long instruments today, outside every rule
//! (audit P9). Every lab here has exactly ONE Single/Long instrument, so measurement is fixed
//! and never decides an assertion.
//!
//! adaptive, benchaware and momentum are simlab heuristics with no published algorithm; they
//! are tested against their own documented spec (doc comments, `descs.rs`,
//! `web/lib/docs/topics/{advanced,priority}.ts`), read in minutes of outstanding work, never
//! in absolute timestamps. Each test states the reading it takes.

mod adaptive;
mod benchaware;
mod heft;
mod lookahead;
mod mct;
mod momentum;

use crate::harness::{Run, chain, file, run_with};

/// One bench of three identical 60-min Multi/Long instruments split 2 + 1 across benches A
/// and B, the hotel on A and the only reader on C. From the momentum audit's `lab.toml`.
pub const SPLIT_LAB: &str = r#"
[lab]
name = "two benches, 2 + 1 equivalent instruments"
[transit]
within_bench = 1.0
between_benches = 1.0
[[bench]]
name = "A"
instruments = [
  { name = "Hotel", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "LA1",   capacity = "multi",  duration = "long",  processing_time = 60.0 },
  { name = "LA2",   capacity = "multi",  duration = "long",  processing_time = 60.0 },
]
[[bench]]
name = "B"
instruments = [ { name = "LB", capacity = "multi", duration = "long", processing_time = 60.0 } ]
[[bench]]
name = "C"
instruments = [ { name = "Reader", capacity = "single", duration = "long", processing_time = 1.0 }, { name = "Bin", capacity = "trash" } ]
"#;

/// The three equivalent instruments of [`SPLIT_LAB`], in file order.
pub const SPLIT: [&str; 3] = ["LA1", "LA2", "LB"];

/// 30 identical one-step experiments (one `liquidslow` at the instrument's own 60 min), all
/// submitted at t=0, on [`SPLIT_LAB`] with admission out of the way.
pub fn burst(rule: &str) -> Run {
    let e = file((0..30).map(|_| chain(0.0, &[("liquidslow", 0.0)])).collect());
    run_with(rule, SPLIT_LAB, &e, crate::harness::SEED, |p, _| p.storage_capacity = 100)
}

/// How many plates each of LA1, LA2, LB served in `r`, after asserting the precondition that
/// each serves one plate at a time (a Multi instrument may host plates concurrently, Q7), so
/// a split of plates is a split of minutes of work.
pub fn split(r: &Run) -> [usize; 3] {
    for n in SPLIT {
        let v = r.at(n);
        assert!(v.windows(2).all(|w| w[1].start >= w[0].end), "precondition: {n} serves one plate at a time");
    }
    SPLIT.map(|n| r.at(n).len())
}

/// The time-of-week twin lab of the placement audit (`p3lab.toml`): two equivalent 10-min
/// liquid handlers, LiqA beside the store on bench A, LiqB beside the only reader on bench B.
pub const TWIN_LAB: &str = r#"
[lab]
name = "time-of-week twin"
[transit]
within_bench = 1.0
between_benches = 1.0
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "single", duration = "short", processing_time = 2.0 },
  { name = "LiqA",  capacity = "multi",  duration = "short", processing_time = 10.0 },
]
[[bench]]
name = "B"
instruments = [
  { name = "LiqB",   capacity = "multi",  duration = "short", processing_time = 10.0 },
  { name = "Reader", capacity = "single", duration = "long",  processing_time = 1.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// What the probe (the last experiment) of a twin run met and did.
pub struct Twin {
    /// The instrument still running the long job when the probe reached its step.
    pub busy: String,
    /// The other handler, idle at that moment.
    pub idle: String,
    /// Where the probe's liquid step ran, and how long it waited there.
    pub chose: String,
    pub wait: f64,
}

/// The twin scenario, `shift` minutes earlier than the audit's late-week version. Four
/// one-step liquid experiments; `long` (0 or 1) is the index of the long one, submitted at
/// t=0 or t=1. Late (shift 0): a 9500-min job; a 10-min job at 7990; the probe at 8990, when
/// the long job has ~515 min left and the other handler has been idle ~980 min. Every time
/// and the long duration move by `shift`, so the RELATIVE state at the probe is identical.
pub fn twin(rule: &str, long: usize, shift: f64) -> Twin {
    let d = |i: usize| if i == long { 9500.0 - shift } else { 10.0 };
    let e = file(vec![
        chain(0.0, &[("liquid", d(0))]),
        chain(1.0, &[("liquid", d(1))]),
        chain(7990.0 - shift, &[("liquid", 10.0)]),
        chain(8990.0 - shift, &[("liquid", 10.0)]),
    ]);
    let r = run_with(rule, TWIN_LAB, &e, crate::harness::SEED, |p, _| p.storage_capacity = 50);
    twin_state(&r, long)
}

/// Reads [`Twin`] off the timetable and asserts the scenario's preconditions: the long job
/// is still running when the probe arrives at its step, and the other handler is idle then.
fn twin_state(r: &Run, long: usize) -> Twin {
    let probe = r.of(3).into_iter().find(|v| v.instrument.as_deref().is_some_and(|n| n.starts_with("Liq"))).expect("probe liquid step");
    let job = r.of(long).into_iter().find(|v| v.end - v.start > 1000.0).expect("long job visit");
    let busy = job.instrument.clone().unwrap_or_default();
    let idle = if busy == "LiqA" { "LiqB" } else { "LiqA" }.to_string();
    assert!(job.end > probe.arrive + 400.0, "precondition: the long job is still running ~500 min past the probe's arrival");
    let others_done = r.at(&idle).iter().filter(|v| v.experiment_id != 3).all(|v| v.end <= probe.arrive - 900.0);
    assert!(others_done, "precondition: {idle} has been idle ~1000 min when the probe arrives");
    Twin { busy, idle, chose: probe.instrument.clone().unwrap_or_default(), wait: probe.start - probe.arrive }
}

/// One bench, one store, a 100-min and a 10-min liquid handler, one reader; 1 min transit.
/// `slow_first` lists SlowLiquid before FastLiquid.
pub fn slow_fast(slow_first: bool) -> String {
    let slow = r#"{ name = "SlowLiquid", capacity = "multi", duration = "short", processing_time = 100.0 },"#;
    let fast = r#"{ name = "FastLiquid", capacity = "multi", duration = "short", processing_time = 10.0 },"#;
    let (a, b) = if slow_first { (slow, fast) } else { (fast, slow) };
    format!(
        "[lab]\nname = \"slow and fast\"\n[transit]\nwithin_bench = 1.0\nbetween_benches = 1.0\n[[bench]]\nname = \"A\"\ninstruments = [\n\
  {{ name = \"Store\", capacity = \"single\", duration = \"short\", processing_time = 2.0 }},\n  {a}\n  {b}\n\
  {{ name = \"Reader\", capacity = \"single\", duration = \"long\", processing_time = 5.0 }},\n  {{ name = \"Bin\", capacity = \"trash\" }},\n]\n"
    )
}
