# Tests, benchmarks and profiling.

import 'bench.just'
import 'profile.just'

# Rust, then web
all:
    #!/bin/bash
    # Both always run, so a red Rust target cannot hide the web stage.
    FAILED=0
    just test::rust || FAILED=1
    just test::web || FAILED=1
    [ $FAILED -eq 0 ] && echo "✅ All tests passed" || { echo "❌ Tests failed"; exit 1; }

# Unit, integration and doc tests, with and without the cloud feature
rust:
    #!/bin/bash
    cd "$(git rev-parse --show-toplevel)" || exit 1
    # --no-fail-fast: one red target must not hide the rest. --workspace: the net/* crates too.
    FAILED=0
    cargo test --workspace --features server --lib --tests --no-fail-fast || FAILED=1
    cargo test --workspace --features server --doc --no-fail-fast || FAILED=1
    # S-117: the cloud arm compiles only with its feature, so nothing above builds it. The lib
    # and the one integration target rerun with it; the transport's own tests are simlab-engine's.
    cargo test --features server,cloud --lib --test it --no-fail-fast || FAILED=1
    cargo test -p simlab-engine --features cloud --lib --no-fail-fast || FAILED=1
    exit $FAILED

# Page and API tests, against a server of their own on :3031
web:
    #!/bin/bash
    set -e
    cd "$(git rev-parse --show-toplevel)"
    just build::web
    just build::server
    # Never the one on :3030: that may be an older build, and somebody may be using it.
    export SIMLAB_API=http://localhost:3031
    ROCKET_PORT=3031 ./target/release/server > /tmp/test-server.log 2>&1 &
    SERVER=$!
    trap 'kill $SERVER 2>/dev/null || true' EXIT
    for _ in $(seq 30); do curl -sf $SIMLAB_API/health >/dev/null && break; sleep 0.5; done
    # Ours, not another process that already held the port.
    kill -0 $SERVER 2>/dev/null || { cat /tmp/test-server.log; exit 1; }
    (cd web && bun run test)

# Every CLI flag family runs and exits 0
cli:
    #!/bin/bash
    cd "$(git rev-parse --show-toplevel)" || exit 1
    cargo build --release --bin simlab || exit 1
    PARAMS=$(mktemp)
    echo '{"dist_balance": 0.3, "burstiness": 0.8}' > "$PARAMS"
    FAILED=0
    while read -r args; do
        if ./target/release/simlab $args --seed 42 </dev/null >/dev/null 2>&1; then echo "  ok    $args"; else echo "  FAIL  $args"; FAILED=1; fi
    done <<ARGS
    -v
    --simple
    -v --simple
    --show-traits
    -d 0.5
    -p $PARAMS --simple
    --samples-min 3 --samples-max 3
    --steps-min 2 --steps-max 2
    --samples-min 1 --samples-max 4 --steps-min 1 --steps-max 3
    --class-mix 2,1,1
    --lab labs/small.toml
    --sweep dist_balance=3
    --day-batch --scheduler planned:srtf
    --day-batch --scheduler replanned:srtf --plan-objective makespan --plan-budget 2
    ARGS
    rm -f "$PARAMS"
    exit $FAILED
