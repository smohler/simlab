//! A lab that states no `[[carrier]]` and no `stack` runs exactly as it did before carriers and
//! stacks existed. The digest below was taken on the engine before they were added (main at
//! 13154a3); a change to it means such a lab's run changed, which none of that work may do.
//!
//! The week is `labs/small.toml` under a generated load with failures, run by five rules, and the
//! digest covers each run's whole `Results` as JSON (every outcome and its path, every figure), so
//! a field added to `Results` that a lab without carriers writes out changes it too.

use super::lab::run_local;

/// FNV-1a, 64 bits: a digest with no dependency, stable across platforms and releases.
fn fnv(bytes: &[u8], mut h: u64) -> u64 {
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Each rule's run of a seeded week on the small lab, its `Results` as JSON, digested in turn.
fn digest() -> u64 {
    let manifest = lab_manifest::load(std::path::Path::new("labs/small.toml")).expect("the example lab");
    let mut h = 0xcbf2_9ce4_8422_2325;
    for rule in ["fcfs", "sjf", "priority", "lookahead", "random"] {
        let mut p = simlab::parameters::Parameters { total_experiments: 150, samples_max: 3, steps_max: 4, fail_rate: 0.05, scheduler_type: rule.to_string(), ..crate::harness::round_the_clock() };
        let (g, events) = simlab::labweek::scenario(&manifest, &mut p, 17).unwrap_or_else(|e| panic!("{rule}: {e}"));
        let r = run_local(simlab::scheduler::from_name(rule).as_ref(), (g, p, events));
        assert!(r.results.carriers.is_none(), "{rule}: a lab without carriers reports none");
        h = fnv(serde_json::to_string(&r.results).expect("results serialize").as_bytes(), h);
    }
    h
}

#[test]
fn a_lab_without_carriers_or_stacks_runs_a_week_exactly_as_before() {
    assert_eq!(digest(), 12_648_550_309_947_009_172, "the week's results changed");
}
