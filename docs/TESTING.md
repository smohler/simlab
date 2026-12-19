# Testing

How simlab is tested, what a test has to prove, and how to profile it. [ARCHITECTURE.md](ARCHITECTURE.md) describes what is under test.

## Running the tests

```bash
just test          # rust + web
just test::rust    # lib, doc and integration tests, every workspace crate
just test::web     # vitest
just test::cli     # the CLI end to end
just test::bench   # the scheduler benchmarks (tiers: quick|resilience|priority|transit|backlog|heavy)
```

Test a single module: `cargo test engine` or `cargo test --test it textbook`. Test granularity: `just test::rust` (lib+doc+integration), `just test::web`, `just test::cli`. Integration tests live in `tests/it/`; unit tests in per-module `tests.rs` files (or inline `mod tests` where the directory is at its subfolder limit).

All integration tests are **one target**, `tests/it/main.rs`, with 9 area subfolders (`harness`, `sched`, `textbook`, `metrics`, `demand`, `cli`, `cloud`, `plant`, `release`) — cargo compiles one target per `tests/*.rs` and per `tests/*/main.rs`, so add a new suite as a file under its area plus a `mod` line, not as a new `tests/*.rs`. `tests/it/harness/` is the shared helper (`crate::harness`): it runs a declared lab on a declared experiment file through the full engine and reads back the timetable, with `#![allow(dead_code)]` because each consumer uses only a subset. Cloud-only items are gated inside `tests/it/cloud/`, so the cloud pass reruns `--test it` with `--features cloud`, and also runs `cargo test -p simlab-engine --features cloud --lib` because the cloud-gated unit tests (`transport/cloud/*tests.rs`, the stub queue) live in `simlab-engine`.

## How rules are tested

- **`tests/it/textbook/`** — per rule, the defining property of the algorithm its name claims (e.g. SJF serves the 6-minute job before the 300-minute one in a deep queue), run through the FULL engine on a declared lab + experiment file (`tests/it/harness/`), asserted on the timetable, with the expected outcome worked out by hand in the doc comment and the scenario's preconditions asserted first. None is ignored; `cargo test --test it textbook` runs them with everything else, and a failing one means a rule has regressed. Never weaken an assertion to make one pass.
- **A new test must fail on the code before the fix.** A test that passes on a lying rule proves nothing.
- **Forbidden bars** — each let 30 fake rules pass with hundreds of green tests: "the rules produce different numbers" or a class count; calling a rule with a hand-built context the engine never builds; recording today's output as the expected value; asserting an order driven by a label. The deleted suites (`tests/it/distinct/`, `sched/classes.rs`, `sched/deepqueue/`, `sched/ordering.rs`) did all four. Don't bring them back.
- **Two rules behaving identically** is acceptable only when the lab genuinely gives them nothing to differ on, shown by a scenario and stated in the UI. Don't explain a collapse away as a "topology degeneracy": these notes once did, for momentum, lookahead and critical, and the audit refuted it.

## Profiling

`just test::prof` (default `samply`) is the only mode that finds hotspots nobody instrumented: it records with `samply record --save-only --no-open --unstable-presymbolicate`, then `profrank` (`src/bin/profrank.rs` + `profrank/rank.rs`) joins the profile against the `.syms.json` sidecar and prints functions/files by self and by inclusive time. **Read inclusive, not self** — release inlining parks ~81% of self time in the engine loop and near-zero everywhere below it.

All modes profile `scripts/profparams.json` (**5 000 experiments**). Before the event core it took ~1.0 s wall and cost was superlinear in `total_experiments` (1 000 = 0.16 s, 5 000 = 0.93 s, 8 000 = 2.2 s, 25 000 = 19.7 s) because `capacity::find_earliest_fit` (73% inclusive) sorted a history that grew with N; the event core deleted that scan (its storage gate is a counter), and with it the run measured 1 000 = 0.07 s, 5 000 = 0.45-0.47 s (within a budget of 0.5 s), 8 000 = 0.76 s, 25 000 = 2.6 s (release, warm). The remaining cost is the core's own loop: routing candidates, the rule's linear queue scans, and the per-completion plan refresh (`work_remaining`, `path_remaining`). Do not go back to short inline flags: a 900-experiment run finishes in 0.01 s, below both sampler and timer resolution. `flame` cannot run unattended on Darwin (needs full Xcode without `--root`, an interactive sudo password with it).

The `profiling` feature now pulls **no crates** — it only switches on the atomic counters in `graph/` (`simlab-model`), `scheduler/` and `engine/` (`simlab-engine`; the root's `profiling` forwards to both; the engine's are the event core's loop time and instant count; the walk's `paths/` counters went with the walk). Those counters are gated `all(feature = "profiling", not(target_arch = "wasm32"))`; a wasm-only gate makes every native release build pay for counters it never reads. All counter reports print to **stderr**, so `-p fixture >/dev/null` still shows them.

## The quality gate

Thresholds live in `quality.toml` and are enforced by `just check` / `just check::done`: CRAP ≥ 30 fails, function length ≤ 16 lines (17-20 warns, 21+ errors), cognitive complexity ≤ 15 (Rust) / cyclomatic ≤ 30 (JS/TS; the JS/TS half is `fallow`; without it the check is SKIPPED and named), file ≤ 250 LOC (251-313 warns, 314+ errors), LCOM ≤ 2 (measured by qlty from `.qlty/qlty.toml`, which is committed: without a config file qlty prints `No qlty config file found` and the check silently reports nothing; qlty counts, per `impl` block, the connected groups of methods that touch the same `self.field`, and reads a call to a method of ANOTHER `impl` block, or `self.method()` inside a closure, as a field of its own — so a trait impl whose methods each call a different helper is several groups; bind `let this = self;` before the closure, or call through one field), ≤ **16** files per directory (`quality.toml` `max_files_per_directory`; `mod.rs` is excluded from the count) + **20** subfolders (stated here only; no check counts subfolders). A check whose tool is missing (fallow, cargo-crap/cargo-llvm-cov, qlty, which is found on `PATH`) prints `SKIPPED: <tool> missing`; `.just/perl/verdict.pl` then names each skip instead of printing ALL CHECKS PASS, and fails when `CI` is set. CI runs clippy's limits, file length, directory size and tsc on every pull request, CRAP and LCOM nightly. Prefer reducing cyclomatic complexity over adding coverage. When a file crosses the limit, split it and leave a header comment saying what moved and that the move was behavior-preserving.
