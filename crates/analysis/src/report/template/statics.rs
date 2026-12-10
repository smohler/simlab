//! Static report text: the per-scenario description table and the two scenario
//! matrices. Split out of `template.rs` (C7): that file was 261 LOC against the
//! 250 limit, and CLAUDE.md wants a table this size in its own statics file.
//! Pure move, no behaviour change.

pub(super) const SCENARIO_DESCS: &[(&str, &str)] = &[
    (
        "NORMAL (baseline)",
        "**Conditions:** 2% fail rate, 30 min downtime - baseline scenario with rare, quickly-recovered failures.",
    ),
    (
        "LONG DOWNTIME",
        "**Conditions:** 2% fail rate, 300 min downtime - rare failures that take extended time to recover.",
    ),
    (
        "EXTREME DOWNTIME",
        "**Conditions:** 2% fail rate, 3000 min downtime - rare failures with catastrophic recovery times.",
    ),
    (
        "FREQUENT FAILURES, BRIEF",
        "**Conditions:** 10% fail rate, 30 min downtime - common failures with quick recovery.",
    ),
    (
        "HIGH IMPACT",
        "**Conditions:** 10% fail rate, 300 min downtime - common failures with extended recovery.",
    ),
    (
        "CRITICAL CONDITIONS",
        "**Conditions:** 10% fail rate, 3000 min downtime - common failures with catastrophic recovery.",
    ),
    (
        "CHAOS (50% fail, quick recovery)",
        "**Conditions:** 50% fail rate (per sample-step, S-61), 30 min downtime - half of processing steps fail but recover quickly.",
    ),
    (
        "DISASTER",
        "**Conditions:** 50% fail rate (per sample-step, S-61), 300 min downtime - half of processing steps fail with extended recovery.",
    ),
    (
        "APOCALYPSE",
        "**Conditions:** 50% fail rate (per sample-step, S-61), 3000 min downtime - half of processing steps fail with catastrophic recovery.",
    ),
    (
        "uniform",
        "**Distribution:** Priority [0-9] - all priority levels equally represented (baseline).",
    ),
    (
        "burst",
        "**Distribution:** Priority [5-9] - only high-priority experiments.",
    ),
    (
        "bimodal",
        "**Distribution:** Priority [0-4] - only low-priority experiments.",
    ),
];

pub(super) const FAILURE_MATRIX: &str = r#"## Scenario Matrix

Testing scheduler resilience across **fail_rate × downtime**:

`fail_rate` is drawn **once per sample per step**, at processing nodes only, so the share of
experiments that reroute is `1 - (1 - fail_rate)^(samples × steps)` — not `fail_rate` per visit.
At the default 1 sample × 1 step the two coincide, which is why the percentages below read as
per-experiment. Storage, measurement and trash never draw (S-61).

| fail_rate | downtime | Label | Description |
|-----------|----------|-------|-------------|
| 2% | 30 min | NORMAL | Baseline - rare failures, quick recovery |
| 2% | 300 min | LONG DOWNTIME | Rare failures, extended recovery |
| 2% | 3000 min | EXTREME DOWNTIME | Rare failures, catastrophic recovery time |
| 10% | 30 min | FREQUENT BRIEF | Common failures, quick recovery |
| 10% | 300 min | HIGH IMPACT | Common failures, extended recovery |
| 10% | 3000 min | CRITICAL | Common failures, catastrophic recovery |
| 50% | 30 min | CHAOS | Half of processing steps fail, quick recovery |
| 50% | 300 min | DISASTER | Half of processing steps fail, extended recovery |
| 50% | 3000 min | APOCALYPSE | Half of processing steps fail, catastrophic recovery |
"#;

pub(super) const PRIORITY_MATRIX: &str = r#"## Priority Distributions

Testing how schedulers handle different priority workloads:

| Distribution | Priority Range | Description |
|--------------|----------------|-------------|
| uniform | [0-9] | All priority levels, baseline |
| burst | [5-9] | Only high-priority experiments |
| bimodal | [0-4] | Only low-priority experiments |
"#;

#[cfg(test)]
mod tests;
