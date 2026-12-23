pub const FAIL_RATES: &[f64] = &[0.02, 0.10, 0.50];
pub const DOWNTIMES: &[f64] = &[30.0, 300.0, 3000.0];

pub const PRIORITY_DISTRIBUTIONS: &[(&str, u8, u8)] =
    &[("uniform", 0, 9), ("burst", 5, 9), ("bimodal", 0, 4)];

pub const TRANSIT_RATIOS: &[(&str, f64, f64)] = &[
    ("2:1", 1.0, 0.5),
    ("4:1", 2.0, 0.5),
    ("8:1", 4.0, 0.5),
    ("16:1", 8.0, 0.5),
    ("32:1", 16.0, 0.5),
];

/// The 35 rules `scheduler::names()` lists (the registry test pins the two as sets). The
/// load-only aliases `greedy` and `critical` are not benched (rebuild slice 1).
pub const ALL_SCHEDULERS: &[&str] = &[
    "random",
    "fcfs",
    "lcfs",
    "balanced",
    "cfs",
    "priority",
    "multilevel",
    "mlfq",
    "lottery",
    "stride",
    "roundrobin",
    "shortestqueue",
    "lookahead",
    "adaptive",
    "mct",
    "heft",
    "benchaware",
    "momentum",
    "sjf",
    "srtf",
    "edf",
    "llf",
    "rms",
    "dms",
    "ljf",
    "lrtf",
    "hrrn",
    "wfq",
    "coffman",
    "prw",
    "ewr",
    "ldr",
    "ucf",
    "car",
    "mixed",
];
