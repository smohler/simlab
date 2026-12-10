# Run things. `sim` is first, so `just run` is one default simulation.

# Simulate, with any simlab flags: just run::sim -v -s 7
[no-cd]
sim *ARGS:
    #!/usr/bin/env bash
    set -eo pipefail
    # S-170: the cloud transport is built in on DEMAND, so a plain run keeps a binary with no
    # net edge. A string, not an array: bash 3.2 calls an empty array unbound under `set -u`.
    FEATURES=""
    case " {{ARGS}} " in *cloud*) FEATURES="--features cloud";; esac
    cargo run --release --bin simlab $FEATURES -- {{ARGS}}

# Build, serve the page on :3030 and open it (Ctrl+C stops it)
web: stop
    #!/bin/bash
    set -e
    cd "$(git rev-parse --show-toplevel)"
    just build::server
    just build::web
    (for _ in $(seq 30); do curl -sf http://localhost:3030/health >/dev/null && break; sleep 0.5; done
     open http://localhost:3030/ 2>/dev/null || true) &
    exec ./target/release/server

# Open the desktop app (macOS only)
app:
    open -a /Applications/simlab.app

# Stop the server on :3030
stop:
    #!/bin/bash
    # LISTEN only: without it lsof also names every browser connected to the page.
    PIDS=$(lsof -nP -ti tcp:3030 -sTCP:LISTEN)
    [ -z "$PIDS" ] || { kill $PIDS; for _ in $(seq 20); do kill -0 $PIDS 2>/dev/null || break; sleep 0.2; done; }
