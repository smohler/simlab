//! prw, priced remaining work: a freed instrument serves the experiment of least
//! `K_j = sum over pools k of price_k x R_jk`, `R_jk` its planned minutes not yet done in pool k
//! and `price_k = 0.05 + W_k / max W`, `W_k` the pool's clearing time (the mean over its up
//! instruments of the rest of the service in progress plus the minutes queued and on their way).
//! Ties go to the entry that joined first.
//!
//! With one pool every price is equal, so the key is a multiple of the remaining work and the
//! order is SRPT's (srtf). It departs from SRPT only by the prices: work in an idle pool counts
//! little, so an experiment whose remaining work lies there is served first.

use super::{chain, run, timetable};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde_json::json;

/// Two storage hotels and a bin: storage is the lab's ONLY pool (Single/Short), and the steps
/// below run on it too.
const ONE_POOL: &str = r#"
[lab]
name = "one pool"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "A"
instruments = [
  { name = "H1", capacity = "single", duration = "short", processing_time = 2.0 },
  { name = "H2", capacity = "single", duration = "short", processing_time = 2.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// 60 experiments over 3 000 minutes, drawn from seed 7: 1 to 3 plates, 1 to 4 `storage` steps
/// (each over every plate, after the one before), every figure drawn from a continuous range so no
/// two experiments ever have equal remaining work (srtf's tie goes to the incumbent, prw's to the
/// first joined; with no tie the two never disagree). About 115 minutes of work each on two
/// hotels: more than they can do, so queues build.
fn week() -> Vec<serde_json::Value> {
    let mut rng = StdRng::seed_from_u64(7);
    let mut submits: Vec<f64> = (0..60).map(|_| rng.gen_range(0.0..3000.0)).collect();
    submits.sort_by(f64::total_cmp);
    submits.into_iter().map(|t| experiment(&mut rng, t)).collect()
}

fn experiment(rng: &mut StdRng, submit: f64) -> serde_json::Value {
    let plates: usize = rng.gen_range(1..=3);
    let all: Vec<usize> = (0..plates).collect();
    let steps: Vec<serde_json::Value> = (0..rng.gen_range(1..=4usize))
        .map(|i| json!({ "kind": "storage", "samples": all, "deps": if i == 0 { vec![] } else { vec![i - 1] }, "duration": rng.gen_range(1.0..40.0) }))
        .collect();
    let mut ends = || (0..plates).map(|_| rng.gen_range(0.5..5.0)).collect::<Vec<f64>>();
    let (retrieve, back) = (ends(), ends());
    json!({ "samples": plates, "submit_time": submit, "steps": steps, "measure": [], "retrieve_min": retrieve, "return_min": back })
}

/// With one pool prw is SRPT: on a seeded week its timetable is srtf's, visit for visit. The
/// order matters on this week: fcfs's timetable differs.
#[test]
fn with_one_pool_the_order_is_srpt() {
    let (srtf, fcfs) = (run("srtf", ONE_POOL, week()), run("fcfs", ONE_POOL, week()));
    assert_ne!(timetable(&srtf), timetable(&fcfs), "precondition: the queue order changes this week");
    let prw = run("prw", ONE_POOL, week());
    assert_eq!(timetable(&prw), timetable(&srtf), "prw with one pool must serve exactly as srtf");
}

/// A hotel, one incubator, one Multi/Short handler `Liq` and one Multi/Long `Slow`: four pools.
const FOUR_POOLS: &str = r#"
[lab]
name = "four pools"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "A"
instruments = [
  { name = "Hotel", capacity = "single", duration = "short", processing_time = 2.0 },
  { name = "Inc",   capacity = "single", duration = "long",  processing_time = 1.0 },
  { name = "Liq",   capacity = "multi",  duration = "short", processing_time = 10.0 },
  { name = "Slow",  capacity = "multi",  duration = "long",  processing_time = 10.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// E0 holds `Inc` 4-104 (100 min); E1 holds `Liq` 8-308 (300 min). B = E2 (t=20) and A = E3
/// (t=30) each incubate 20 min, then B has 50 min on the busy `Liq` and A 100 min on the idle
/// `Slow`; B waits at `Inc` from 24, A from 34.
///
/// By hand at 104, when `Inc` frees: `W_Inc` = 40 (the two 20-min entries), `W_Liq` = 204 (the
/// rest of E1), `W_Slow` = 0, `W_Hotel` at most 2 (E0's return), so `max W` = 204 and the prices
/// are 0.05 + 40/204 = 0.246 (Inc), 1.05 (Liq), 0.05 (Slow) and at most 0.06 (Hotel). Each has its
/// 2-min return left: K_B = 0.246 x 20 + 1.05 x 50 + 0.12 = 57.5 and
/// K_A = 0.246 x 20 + 0.05 x 100 + 0.12 = 10.0. prw serves A at 104 and B at 124. srtf serves B (72 minutes left against A's
/// 122), and so does fcfs (B joined first).
#[test]
fn an_experiment_whose_work_lies_in_an_idle_pool_goes_first() {
    let jobs = || vec![chain(0.0, &[("incubate", 100.0)]), chain(1.0, &[("liquid", 300.0)]), chain(20.0, &[("incubate", 20.0), ("liquid", 50.0)]), chain(30.0, &[("incubate", 20.0), ("liquidslow", 100.0)])];
    let srtf = run("srtf", FOUR_POOLS, jobs());
    assert_eq!(srtf.at("Inc")[0].end, 104.0, "precondition: E0 frees Inc at 104");
    assert_eq!(srtf.at("Liq")[0].end, 308.0, "precondition: E1 holds Liq until 308");
    assert_eq!((srtf.start(2, "Inc"), srtf.start(3, "Inc")), (104.0, 124.0), "SRPT serves B (less work left) first");
    let prw = run("prw", FOUR_POOLS, jobs());
    assert!(prw.of(2)[1].arrive <= 104.0 && prw.of(3)[1].arrive <= 104.0, "precondition: both wait at Inc at 104");
    assert_eq!((prw.start(3, "Inc"), prw.start(2, "Inc")), (104.0, 124.0), "prw: A, whose work lies in the idle pool, goes first");
}
