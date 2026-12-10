#!/bin/bash
# Runs EVERY just target defined in justfile + .just/*.just, as a developer
# would type it, and reports which ones exit non-zero.
#
# Renames break recipes silently (a bench target, a dropped flag, a feature that no
# longer links), and nothing else pins them.
#
# This checks the ENTRY POINTS, not the simulation: a target passes if it exits
# 0. No metric values are asserted — that is the Rust suites' job.
#
# Target list comes from `just --summary`, never a hardcoded copy, so a target
# added tomorrow is covered without editing this file.
#
# Usage:
#   scripts/justtargets.sh              # every target except the SKIP list
#   scripts/justtargets.sh --all        # also run the slow/interactive ones
#   scripts/justtargets.sh prof bench   # only targets matching these patterns

set -uo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

LOGDIR=$(mktemp -d)

# Targets NOT run by default:
#
#   build::all, build::app, update::*  minutes of building; update also replaces what is live
#   build::clean                       wipes target/, so every later target rebuilds cold
#   test::all, test::rust              the suites themselves
#   check::*                           the gate itself
#   run::web, run::app, run::stop      block, open a window, or stop a server in use
#   test::bench, test::prof            all schedulers x 10 iterations; a sampling profiler
#
# --all overrides this. Everything else runs.
SKIP='^(build::(all|app|clean)|update::.*|test::(all|rust|bench|prof)|check::.*|run::(web|app|stop))$'

# Targets taking a mode/args parameter, run once per documented value so a
# renamed cargo target or flag inside a `case` branch is actually reached.
# `just --summary` lists the recipe name alone and never these values.
PARAMETERIZED=(
    "test::prof criterion"
    "test::bench quick"
    "run::sim --simple --seed 42"
)

targets() {
    just --summary | tr ' ' '\n' | grep -v '^$' | sort
}

selected() {
    local t
    while read -r t; do
        [[ ${RUN_ALL:-0} == 0 && $t =~ $SKIP ]] && continue
        printf '%s\n' "$t"
    done < <(targets)
    [[ ${RUN_ALL:-0} == 0 ]] && printf '%s\n' "${PARAMETERIZED[@]}"
}

main() {
    [[ ${1:-} == --all ]] && { RUN_ALL=1; shift; }
    local patterns=("$@") failed=() count=0

    while read -r target; do
        if ((${#patterns[@]})); then
            local match=0 p
            for p in "${patterns[@]}"; do [[ $target == *"$p"* ]] && match=1; done
            ((match)) || continue
        fi
        count=$((count + 1))
        local log="$LOGDIR/$(echo "$target" | tr ' /:' '___').log"
        printf '  %-44s ' "just $target"
        # stdin from /dev/null: a target that prompts must fail on EOF, not hang
        # waiting for a keystroke that a non-interactive run will never send.
        if just $target </dev/null >"$log" 2>&1; then
            echo "✅"
        else
            local rc=$?
            echo "❌ exit $rc"
            failed+=("$target|$rc|$log")
        fi
    done < <(selected)

    report "$count" "${failed[@]+"${failed[@]}"}"
}

report() {
    local count=$1; shift
    local failed=("$@")
    echo ""
    if ((${#failed[@]} == 0)); then
        echo "✅ all $count just targets exited 0"
        rm -rf "$LOGDIR"
        exit 0
    fi
    echo "❌ ${#failed[@]}/$count just targets failed:"
    local entry
    for entry in "${failed[@]}"; do
        IFS='|' read -r target rc log <<<"$entry"
        echo ""
        echo "--- just $target (exit $rc) — last 15 lines ---"
        tail -15 "$log"
    done
    echo ""
    echo "Full logs: $LOGDIR"
    exit 1
}

echo "🎯 Running every just target"
echo ""
main "$@"
