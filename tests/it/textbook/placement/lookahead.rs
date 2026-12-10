//! lookahead, one-step lookahead placement. Literature form: Lookahead-HEFT, Bittencourt,
//! Sakellariou & Madeira, "DAG Scheduling Using a Lookahead Variant of the Heterogeneous
//! Earliest Finish Time Algorithm", PDP 2010: a candidate processor for the current task is
//! scored by tentatively placing the task's CHILDREN by EFT on top of it, and the processor
//! minimising the children's EFT wins. Own spec (lookahead.rs, priority.ts): "looks one step
//! ahead", "the cheapest expected next hop". Lab mapping: choose the instrument for this
//! step that minimises the earliest finish of the experiment's NEXT declared step.
//!
//! These scenarios make the next step a DECLARED processing step whose class has one
//! instrument, so they do not depend on measurement routing. A lookahead whose next stage
//! is measurement (the default walk: samples = steps = 1) cannot be tested today, because
//! measurement is placed at random among Single/Long instruments, outside every rule (P9).
//!
//! Today (audit): it never sees the next step (`remaining_path` is always empty); it ranks by
//! residual, then by mean transit to instruments of its OWN class, then by id.

use crate::harness::{chain, file, run};

/// Store alone on bench C; bench A holds LiqA and the only shaker (Multi/Long); bench B
/// holds LiqB and the only incubator (Single/Long, so also the only measurement instrument).
/// All 10 min; 1 min within a bench, 50 between. `a_first` lists bench A before bench B.
fn lab(a_first: bool) -> String {
    let a = "[[bench]]\nname = \"A\"\ninstruments = [\n  { name = \"LiqA\", capacity = \"multi\", duration = \"short\", processing_time = 10.0 },\n  { name = \"Shaker\", capacity = \"multi\", duration = \"long\", processing_time = 10.0 },\n]\n";
    let b = "[[bench]]\nname = \"B\"\ninstruments = [\n  { name = \"LiqB\", capacity = \"multi\", duration = \"short\", processing_time = 10.0 },\n  { name = \"Incub\", capacity = \"single\", duration = \"long\", processing_time = 10.0 },\n]\n";
    let c = "[[bench]]\nname = \"C\"\ninstruments = [ { name = \"Store\", capacity = \"single\", duration = \"short\", processing_time = 2.0 }, { name = \"Bin\", capacity = \"trash\" } ]\n";
    let (x, y) = if a_first { (a, b) } else { (b, a) };
    format!("[lab]\nname = \"next step decides\"\n[transit]\nwithin_bench = 1.0\nbetween_benches = 50.0\n{x}{y}{c}")
}

/// Bittencourt et al.: when the current step's EFT ties, the candidate from which the next
/// step finishes earliest wins, so changing ONLY the next step's class changes the choice.
///
/// Scenario: one experiment, liquid then `next`, no declared durations. The store is 50 min
/// from both handlers, so the liquid step's EFT ties: 4 + 50 + 10 = 64 on LiqA or LiqB
/// (precondition: it starts at 54 either way). By hand, next = liquidslow (shaker on A):
/// from LiqA 64 + 1 + 10 = 75, from LiqB 64 + 50 + 10 = 124, so LiqA. next = incubate
/// (incubator on B): from LiqB 75, from LiqA 124, so LiqB. Same in both file orders.
/// Today: the first-listed handler every time (ties on residual and same-class centrality).
#[test]
fn lookahead_puts_a_step_beside_the_instrument_its_next_step_needs() {
    for a_first in [true, false] {
        for (next, want) in [("liquidslow", "LiqA"), ("incubate", "LiqB")] {
            let r = run("lookahead", &lab(a_first), &file(vec![chain(0.0, &[("liquid", 0.0), (next, 0.0)])]));
            assert_eq!(r.of(0)[1].start, 54.0, "precondition: the liquid step's own EFT ties on either handler");
            let why = format!("Lookahead-HEFT: min EFT of the NEXT step ({next}); bench A listed first: {a_first}");
            assert_eq!(r.path(0)[1], want, "{why}");
        }
    }
}

/// The audit's next-hop probe (`lalab.toml`): bench B, listed first, holds the store, LiqB
/// and the only incubator; bench A holds LiqA1 and LiqA2. 1 min within a bench, 50 between.
const NEAR_LAB: &str = r#"
[lab]
name = "next hop on the home bench"
[transit]
within_bench = 1.0
between_benches = 50.0
[[bench]]
name = "B"
instruments = [
  { name = "Store", capacity = "single", duration = "short", processing_time = 2.0 },
  { name = "LiqB",  capacity = "multi",  duration = "short", processing_time = 10.0 },
  { name = "Incub", capacity = "single", duration = "long",  processing_time = 10.0 },
]
[[bench]]
name = "A"
instruments = [
  { name = "LiqA1", capacity = "multi", duration = "short", processing_time = 10.0 },
  { name = "LiqA2", capacity = "multi", duration = "short", processing_time = 10.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// The spec's "cheapest expected next hop" is the hop to where the plate goes NEXT, not the
/// mean distance to other instruments of the same class.
///
/// Scenario: one experiment, liquid then incubate, no declared durations. By hand via LiqB:
/// retrieve [0, 4], LiqB [5, 15], Incub [16, 26], measured on Incub [26, 36], returned by ~39.
/// Via an A handler each leg crosses benches (50 min out, 50 back), finishing ~137. So LiqB.
/// Today: LiqA1, because its same-class peers average 25.5 min away against LiqB's 50.
#[test]
fn lookahead_keeps_the_plate_where_its_next_step_is() {
    let r = run("lookahead", NEAR_LAB, &file(vec![chain(0.0, &[("liquid", 0.0), ("incubate", 0.0)])]));
    assert_eq!(r.path(0)[2], "Incub", "precondition: the incubate step has one instrument");
    assert_eq!(r.path(0)[1], "LiqB", "lookahead: the next hop (to Incub on bench B) costs 1 min from LiqB, 50 from bench A");
    assert!(r.finish(0) < 50.0, "lookahead: the experiment finishes by ~39 when the next hop stays on bench B");
}
