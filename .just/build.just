# Compile. One recipe per artifact, and every other module builds through these.

# CLI, server and web page
all: cli server web

# target/release/simlab
cli:
    cargo build --release --bin simlab

# target/release/simlab with the CP-SAT planner (needs OR-tools)
cli-cpsat:
    # `cpsat` links OR-tools' shared library: Homebrew's (`brew install or-tools`) unless
    # ORTOOLS_PREFIX names another installation (the directory holding its lib/). Not in `cli`,
    # so everyday builds and CI need no OR-tools; the shipped builds (`update::cli`, `app`) have it.
    cargo build --release --bin simlab --features cpsat

# target/release/server
server:
    # `cloud` (S-129): without it the Deploy panel cannot address a fleet. The one place the
    # served binary is built: a plain `cargo build --release` replaces it with one that cannot.
    cargo build --release --bin server --features cloud

# WASM, styles and page bundles
web:
    #!/bin/bash
    set -e
    cd "$(git rev-parse --show-toplevel)"
    (cd wasm && wasm-pack build --target web --out-dir ../web/pkg --no-typescript)
    # web/node_modules is untracked: sync it to bun.lock every run (a no-op when in sync).
    (cd web && bun install --frozen-lockfile)
    (cd web && bunx tailwindcss -i ./src/styles/main.css -o ./dist/styles.css --minify)
    # SIMLAB_STATIC=1 in the environment builds the page for a host with no simlab server
    # (lib/staticmode.ts, #76): Deploy, Logs and Cloud gone, server-sized runs refused by name.
    # Anything else builds the served page. The book reads it too, for the same topics.
    STATIC='""'
    if [ "${SIMLAB_STATIC:-}" = 1 ]; then STATIC='"1"'; fi
    # The commit: a bug report names it (apps/report/facts.ts), and every URL the two bundles
    # load carries it as `?v=` (#78, lib/http/version.ts), so no cache pairs files of two builds.
    COMMIT=$(git describe --always --dirty)
    # Both bundles leave the WASM package out and load web/pkg/ through web/wasm.ts, so the page
    # and the worker fetch one glue and one binary under one URL (#83). bun matches an external
    # by pattern: the plain path `./pkg/simlab_wasm.js` matched nothing and inlined the glue.
    bun build web/apps/render/index.ts --outfile=web/render.js --format=esm --external='./pkg/*' \
        --define SIMLAB_COMMIT="\"$COMMIT\"" --define SIMLAB_STATIC="$STATIC"
    # The analysis worker: its own bundle, loading the same WASM package.
    bun build web/apps/analysis/worker.ts --outfile=web/analysis.js --format=esm --external='./pkg/*' \
        --define SIMLAB_COMMIT="\"$COMMIT\""
    # The glue's import, which no define can reach: stamped after bundling.
    bun web/tools/stamp.ts "$COMMIT" web/render.js web/analysis.js
    bun build web/apps/book/index.ts --outfile=web/docs.js --format=esm --define SIMLAB_STATIC="$STATIC"

# simlab.app, the desktop app, with CP-SAT and OR-tools bundled (macOS only)
app:
    ../scripts/desktop.sh

# Delete build output, keeping the fleet's run archive
clean:
    #!/bin/bash
    cd "$(git rev-parse --show-toplevel)" || exit 1
    # Everything `cargo clean` removes EXCEPT `target/fleet/`: its `archive/` is the fleet's
    # run history (RDS dies with the fleet) and `host/report.txt` a detached run's report.
    find target -mindepth 1 -maxdepth 1 ! -name fleet -exec rm -rf {} + 2>/dev/null || true
    rm -rf web/pkg web/render.js web/analysis.js web/docs.js web/dist web/simlab_wasm_bg.wasm
    # NOT `rm -rf .qlty`: 4 files in there are TRACKED config; `.qlty/.gitignore` decides.
    git clean -fdX .qlty
    rm -f *.profraw *.profdata
    # Docker's stale layers, minus the cargo cache MOUNTS that keep a fleet rebuild at ~23 s.
    if docker info >/dev/null 2>&1; then
        docker builder prune -f --filter type=regular | tail -1
    fi
