# Profiling. Default is `samply`: it is the only mode that
# answers "what is eating clock cycles" without anyone hand-placing a counter.
# `instr` (the old default) reports only sites someone already wrapped, and is kept
# because it is the sole source of exact per-call counts. `flame` cannot run
# unattended on Darwin: without --root it needs full Xcode for xctrace, and with
# --root it needs an interactive sudo password.
#
# All modes profile `scripts/profparams.json` (5000 experiments). The old inline
# `--samples-min 4 ...` flags produced a 900-experiment run that finished in 0.01s — too
# short for a sampler to collect a usable number of samples, and below timer resolution
# for per-section attribution. Before rebuild slice 5b the fixture took ~1.0s, superlinear
# in total_experiments (capacity::find_earliest_fit, 73% inclusive, sorted a history that
# grew with N); the event core deleted that scan and takes ~0.47s (measured at slice 5b).
# Find the hot spots: samply, instr, flame (macOS only, asks for sudo) or criterion
prof mode="samply":
    #!/bin/bash
    set -e
    cd "$(git rev-parse --show-toplevel)" || exit 1
    FIXTURE=scripts/profparams.json
    # Plain .json, not .json.gz: `profrank` reads the profile directly, so the
    # uncompressed path keeps it free of a gzip dependency. samply names the
    # sidecar `simlab-prof.syms.json` for this output path.
    PROFILE=/tmp/simlab-prof.json
    case "{{mode}}" in
        samply)
            echo "🎯 Sampling with samply, then ranking..."
            # --save-only --no-open: never opens a browser, so this runs unattended.
            # --unstable-presymbolicate writes the .syms.json sidecar without which
            # every frame is a bare hex address. Profile goes to /tmp, not the repo.
            cargo build --release --bin simlab --bin profrank
            samply record --save-only --no-open --unstable-presymbolicate \
                -o "$PROFILE" --rate 4000 ./target/release/simlab -p "$FIXTURE" >/dev/null
            ./target/release/profrank "$PROFILE"
            ;;
        flame)
            echo "🔥 Running flamegraph profiling (needs an interactive sudo password)..."
            cargo flamegraph --root --bin simlab --features profiling -- -p "$FIXTURE"
            ;;
        instr)
            echo "📊 Running instrumentation profiling..."
            cargo run --release --features profiling --bin simlab -- -p "$FIXTURE"
            ;;
        criterion)
            echo "⏱️  Running criterion benchmarks..."
            cargo bench --bench paths_hotspots
            ;;
        *)
            echo "❌ Unknown profile mode: {{mode}}"
            echo "Available modes: samply, instr, flame, criterion"
            exit 1
            ;;
    esac
