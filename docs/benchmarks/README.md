# Benchmarks

Each benchmark runs all 29 scheduling rules on the same work and compares them. Run from the repository root:

| Command | Varies | Lab | Work |
|---|---|---|---|
| `just test::bench quick` | nothing (one smoke run) | small | first 200 experiments, 2 plates, 2 steps |
| `just test::bench` | nothing | medium | 900 experiments, 1–3 plates, 1–3 steps |
| `just test::bench heavy` | nothing | large | first 2,000 of 5,760 experiments, 1–16 plates, 1–10 steps |
| `just test::bench resilience` | fail rate 2, 10, 50% × downtime 30, 300, 3,000 min | medium | as the default |
| `just test::bench priority` | priorities 0–9, 5–9, 0–4 | medium | as the default |
| `just test::bench transit` | bench-to-bench ÷ within-bench time: 2, 4, 8, 16, 32 | medium | as the default |
| `just test::bench backlog` | storage capacity 10, 25, 50, 100, 200 | medium | as the default |

All but `quick` average 10 seeded runs per scenario. The recipes' settings are in [`.just/bench.just`](../../.just/bench.just).

| Lab | Benches × instruments | Total |
|---|---|---|
| small | 3 × 6 | 18 |
| medium | 10 × 10 | 100 |
| large | 12 × 18 | 216 |

## Reports

Every benchmark prints its results. All but `quick` also write `{type}_report.md`, `{type}_report.json` and `{type}_badges.json` here, where `{type}` is `schedulers` (default and heavy), `2d` (resilience), `priority`, `transit` or `backlog`. They are git-ignored: rerun a benchmark to get current ones. `heavy` overwrites the default's.

**Efficiency** is the mean over experiments of the share of an experiment's time, once started, spent on instruments instead of travelling or waiting. Time in the queue to enter the lab isn't in it; that is reported as backlog.

At light load most rules score alike, so a "winner" by a fraction of a percent means little.
