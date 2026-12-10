# Compare the schedulers: quick, default, resilience, priority, transit, backlog or heavy
bench mode="default":
    #!/bin/bash
    set -e
    cd "$(git rev-parse --show-toplevel)"
    # Medium facility, samples and steps 1-3, 900 experiments, unless the mode says otherwise.
    MEDIUM='{"bpa_num":10,"ipb_num":10,"samples_min":1,"samples_max":3,"steps_min":1,"steps_max":3,"total_experiments":900,"storage_capacity":80}'
    HEAVY='{"bpa_num":12,"ipb_num":18,"samples_min":1,"samples_max":16,"steps_min":1,"steps_max":10,"total_experiments":5760,"storage_capacity":100}'
    P=$(mktemp)
    trap 'rm -f "$P"' EXIT
    echo "$MEDIUM" > "$P"
    case "{{mode}}" in
        quick)   ARGS="--bench quick --seed 42" ;;
        default) ARGS="-p $P --bench standard --bench-iterations 10 --bench-experiments 5000" ;;
        heavy)   echo "$HEAVY" > "$P"; ARGS="-p $P --bench standard --bench-iterations 10 --bench-experiments 2000" ;;
        backlog) echo "${MEDIUM/,\"storage_capacity\":80/}" > "$P"; ARGS="-p $P --bench backlog --bench-iterations 10" ;;
        resilience|priority|transit) ARGS="-p $P --bench {{mode}} --bench-iterations 10" ;;
        *) echo "Unknown mode: {{mode}}. One of: quick default resilience priority transit backlog heavy"; exit 1 ;;
    esac
    cargo run --release --bin simlab -- $ARGS
