# CLAUDE.md

Guidance for Claude Code (claude.ai/code) in this repository. The durable documentation is in `docs/`: read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) before searching for a module (the root package is a facade over `crates/`), and [docs/TESTING.md](docs/TESTING.md) before writing a test.

## Project

**simlab** is a discrete-event simulator of plates moving through an automated laboratory: a week (10,080 simulated minutes) of experiments, each routed storage → processing → measurement under one of 35 scheduling rules (any of which can also plan a day in advance: `planned:<rule>`, `replanned:<rule>`), with failures that reroute work. Simulated minutes are the unit of every timing parameter.

The CLI (for agents), the web page (for people running a lab) and the desktop app (for engineers designing one) are presentation layers over ONE engine. **The test for new work: would another layer need this too? Then it goes in the shared core (`crates/`, or `src/serverlib` for what is served), not in a layer.** A real lab behind them (instruments as containers, live telemetry) is far off and must not be described as working. Known gaps are GitHub issues, never lists in this file.

## Commands

[mise](https://mise.jdx.dev) (`mise install`) pins every tool (Rust with the `wasm32-unknown-unknown` target, just, bun, qlty, wasm-pack) to the versions in `mise.toml`. `just` has five root commands, each a module in `.just/`; `just` alone lists everything. `.just/build.just` is the only place an artifact is built.

```bash
just build     # ::cli ::server ::web ::app ::clean   (`just clean` works too)
just test      # ::rust ::web ::cli ::bench [tier] ::prof [mode]   (bare = rust + web)
just check     # full static analysis; ::done = the same, pass or fail only
just run       # one default simulation; ::sim ARGS (any simlab flags) ::web (:3030) ::app ::stop
just update    # rebuild and put live; ::cli ::web (restarts :3030) ::app (/Applications)
```

One module: `cargo test engine`, or `cargo test --test it textbook`. All integration tests are ONE target, `tests/it/main.rs`: add a suite as a file under its area plus a `mod` line, never a new `tests/*.rs`. When running a binary with `cargo run`, always name it (`--bin simlab`, `--bin server`).

**Do NOT add new `just` recipes without explicit user request**: the justfile interface is curated.

## Rules that are easy to break

- **Each scheduling rule is the real algorithm on real inputs.** No silent proxy, no unannounced adaptation, no rule quietly behaving as another; a stderr note is not disclosure. A new test must fail on the code before the fix, and the forbidden test bars in docs/TESTING.md stay forbidden. Never weaken a textbook assertion to make it pass.
- **Measure, do not grade.** No built-in pass mark or target band for a lab; show the figures and let the person judge.
- **Never add `cloud` to the default features**: a plain build must not become a networked binary. `workspace_default_members == [simlab]` is IMPLICIT (no `default-members` key); adding one changes what every unqualified `cargo` command in `.just/` and `scripts/` builds.
- **A new input stream gets its own seed salt**, never an existing rng, or every later draw shifts.
- **Code goes in the crate of its layer** and is re-exported from that crate's `lib.rs` and the root's, so call sites keep their paths. A lower crate never reaches up.

## Gotchas

- **`DistributionParams` is an `untagged` serde enum: variant ORDER matters.** Beta must come before Uniform, or `{alpha,beta,min,max}` silently matches Uniform and drops alpha/beta (`tests/it/demand/distribution_sensitivity.rs` guards it).
- **`/api/*` 404**: the browser is on the wrong port (Rocket serves the static files AND the API on :3030; never also run `npx serve`), or a stale binary holds the port (`lsof -ti:3030 | xargs kill -9` and `pkill -9 -f "target.*server"`).
- **Port 8000 is hard-coded twice** (`src/fidelity/bridge.rs` `DEFAULT_QUEUE`, `net/bridge/src/main.rs` `QUEUE`): anything else on 8000 makes the fleet's bring-up unwind.
- **Web styling** lives only in `web/lib/design-tokens.ts` (canvas) and `web/src/styles/` (CSS): no inline `style=`, no hard-coded colors or fonts. `main.css`'s `@import` order IS the cascade. A rule that sets `display` needs a `[hidden]` companion.
- **Web tests are vitest** (`just test::web`); do not re-add jest. Every module imports the engine through `web/wasm.ts`, never `pkg/` directly. Run the dead-code audits in docs/ARCHITECTURE.md before adding to `web/`.
- **Every explanation on the page goes through `widgets/popover.ts`**, and every instrument is drawn with the class icons in `web/lib/icons.ts`. Explanations open on click; the page shows only essentials at rest.
- **A simulated week costs about 0.05 s of wall clock.** The cost centre is aggregate sweeps (`--bench`, `--sweep`), never the single run; `SIM_CLOCK_RATIO` is a modelling constant, not a runtime. Profile with `just test::prof` and read inclusive time, not self.
- **`Cargo.lock` holds `proc-macro-crate` at 2.0.0**: 2.0.1 and 2.0.2 pin `toml_datetime` and drag the workspace's toml down; a `cargo update` must keep it there. The desktop app stays on the Tauri 2.11 line until moving to 2.12+ is done as its own change.

## Code quality

`quality.toml` holds the limits that `just check` enforces: CRAP below 30, functions of at most 16 lines, cognitive complexity at most 15 (Rust), files of at most 250 lines, at most 16 files per directory (`mod.rs` not counted), LCOM at most 2 (qlty, configured by the committed `.qlty/qlty.toml`). When a file crosses a limit, split it and leave a header comment saying what moved and that the move was behaviour-preserving. A skipped check is named, never passed silently. Details in docs/TESTING.md.
