# Code quality checking with unified output table
# All checks output JSON Lines, aggregated by format-table.pl

# Every check, with a table of what fails
all:
    #!/bin/bash
    set -e
    cd "$(git rev-parse --show-toplevel)" || exit 1
    echo "🔍 Running quality checks..."
    echo "   Checking: CLIPPY, CRAP (Rust+JS), Complexity, TypeScript, LCOM, File Length, Directory Size, Duplication"
    echo ""

    # clippy.toml resolves by walking up from each PACKAGE manifest, so a
    # net/<crate>/clippy.toml or wasm/clippy.toml would take precedence over the
    # root's and silently relax the 16-line rule for that crate -- with no output
    # saying so. Checked here rather than in _check-clippy because it is a repo
    # invariant, not a finding: there is exactly one clippy.toml and it is the
    # root's. (S-76 catches the other direction, where clippy resolves nothing.)
    ! find net wasm -name 'clippy.toml' -o -name '.clippy.toml' | grep -q . || \
        (echo "member clippy.toml overrides root" && exit 1)

    TMPFILE=$(mktemp)
    FAILED=0

    (
        just check::_check-clippy
        just check::_check-crap-rust
        just check::_check-fallow
        just check::_check-typescript
        just check::_check-lcom
        just check::_check-file-length
        just check::_check-directory-size
    ) > "$TMPFILE" 2>&1 || true

    # A check whose tool is missing prints `SKIPPED: <tool> missing`; the verdict names
    # each one, never calls that a full pass, and fails under CI=1 (#69).
    perl .just/perl/verdict.pl all < "$TMPFILE" || FAILED=1
    rm -f "$TMPFILE"
    exit $FAILED

# The same checks, pass or fail only
done:
    #!/bin/bash
    cd "$(git rev-parse --show-toplevel)" || exit 1
    TMPFILE=$(mktemp)

    (
        just check::_check-clippy
        just check::_check-crap-rust
        just check::_check-fallow
        just check::_check-typescript
        just check::_check-lcom
        just check::_check-file-length
        just check::_check-directory-size
    ) > "$TMPFILE" 2>&1 || true

    FAILED=0
    perl .just/perl/verdict.pl done < "$TMPFILE" || FAILED=1
    rm -f "$TMPFILE"
    exit $FAILED

# Check Rust clippy warnings (function length, cognitive complexity)
_check-clippy:
    #!/bin/bash
    cd "$(git rev-parse --show-toplevel)" || exit 1
    # Graduated function-length / cognitive-complexity thresholds. --workspace is
    # load bearing: without it these lint the root package only, and the 5 net/*
    # crates - the whole point of the merge - go ungated.
    cargo clippy --workspace --message-format=json -- -W clippy::too_many_lines -W clippy::cognitive_complexity 2>&1 | perl .just/perl/parse-clippy-json.pl
    # Full clippy gate: ANY warning fails, across the native build (all features
    # + tests) AND the WASM target — the latter exercises cfg(wasm32) code paths
    # that the native build never compiles.
    # `cloud` is in the list since S-182: the comment said "all features" while the
    # command said two, so `src/fidelity/queue.rs`, `census/`, the `Cloud`
    # transport and every `tests/fleet/` target — the deliverable — went unlinted, and
    # an expect_fun_call sat in switch.rs until a hand-run cloud clippy found it.
    cargo clippy --workspace --features "server,cloud" --all-targets --message-format=json 2>&1 | perl .just/perl/parse-clippy-strict.pl native
    (cd wasm && cargo clippy --target wasm32-unknown-unknown --message-format=json 2>&1) | perl .just/perl/parse-clippy-strict.pl wasm

# Check Rust CRAP scores
_check-crap-rust:
    #!/bin/bash
    cd "$(git rev-parse --show-toplevel)" || exit 1
    if command -v cargo-crap &> /dev/null && command -v cargo-llvm-cov &> /dev/null; then
        # --workspace: root-package-only coverage left every net/* crate out of CRAP.
        # Reuse lcov.info unless any .rs is newer than it. This instrumented build is
        # the most expensive step in the gate (~12 min on the merged workspace) and the
        # gate is invoked repeatedly per batch. Errs toward rebuilding, so a stale
        # artifact cannot produce a false green.
        #
        # The freshness test walks the tree rather than `git ls-files | xargs find`:
        # BSD find takes paths BEFORE the expression, so xargs appending them after
        # `-newer` made every invocation exit "illegal option -- n" into a suppressed
        # stderr, print nothing, and skip the rebuild. lcov.info then went stale for
        # days and scored brand-new functions at `coverage n/a` — precisely the false
        # reading the reuse comment above says cannot happen. Untracked sources now
        # count too, which is the safe direction.
        #
        # S-128: the rebuild was `&> /dev/null || true`, which discarded its own error and
        # fell through to score CRAP against whatever lcov.info was on disk — observed
        # returning "ALL CHECKS PASS" in 1m32s (a real run is ~12-20 min) against a report
        # 8 minutes older than the edited source, i.e. exactly the false green the reuse
        # comment above claims cannot happen. A failed rebuild now scores NOTHING and emits
        # a finding, which fails `check`/`done` because both fail on any output at all: a
        # gate that cannot measure coverage must not report on coverage. No retry — the
        # step is the most expensive in the gate and the log says what to rerun.
        LOG=target/lcov-rebuild.log
        if [ ! -f lcov.info ] \
           || [ -n "$(find . -name '*.rs' -newer lcov.info -not -path './target/*' -print -quit)" ]; then
            mkdir -p target
            if ! cargo llvm-cov --workspace --lib --tests --lcov --output-path lcov.info --quiet > "$LOG" 2>&1; then
                # Sanitized to alphanumerics and a little punctuation: a quote or a
                # backslash from rustc would make this line undecodable JSON, and
                # format-table.pl SKIPS a line it cannot decode — which would turn the
                # loudest failure in the gate back into the silence it replaces.
                WHY=$(grep -m1 -E '^(error|thread|warning: unable)' "$LOG" \
                      | tr -cd '[:alnum:][:space:]:._/=<>()-' | cut -c1-90)
                printf '{"category":"CRAP-RUST","location":"lcov.info","description":"coverage rebuild FAILED so CRAP was NOT scored: %s (full output: %s)"}\n' \
                    "${WHY:-no error line in the log}" "$LOG"
                rm -f *.profraw *.profdata
                exit 0
            fi
            rm -f "$LOG"
        fi
        if [ -f lcov.info ]; then
            cargo-crap --min 30 --lcov lcov.info --format sarif 2>/dev/null | perl .just/perl/parse-sarif.pl CRAP-RUST
            rm -f *.profraw *.profdata
        fi
    else
        # Read by verdict.pl: named, never a silent pass, and a failure under CI=1 (#69).
        command -v cargo-crap &> /dev/null || echo "SKIPPED: cargo-crap missing (CRAP-RUST not scored)"
        command -v cargo-llvm-cov &> /dev/null || echo "SKIPPED: cargo-llvm-cov missing (CRAP-RUST not scored)"
    fi

# Check JS/TS with fallow (CRAP, complexity, duplication)
_check-fallow:
    #!/bin/bash
    cd "$(git rev-parse --show-toplevel)" || exit 1
    if command -v fallow &> /dev/null; then
        (cd web && fallow health --max-crap 30 --complexity --format json 2>&1 | perl ../.just/perl/parse-fallow-json.pl health) || true
        (cd web && fallow dupes --format json 2>&1 | perl ../.just/perl/parse-fallow-json.pl duplication) || true
    else
        echo "SKIPPED: fallow missing (JS/TS CRAP, complexity and duplication not checked)"
    fi

# Check TypeScript type errors
_check-typescript:
    #!/bin/bash
    cd "$(git rev-parse --show-toplevel)" || exit 1
    (cd web && bunx tsc --noEmit --skipLibCheck 2>&1 | perl ../.just/perl/parse-typescript.pl) || true

# Check LCOM (Lack of Cohesion of Methods)
_check-lcom:
    #!/bin/bash
    cd "$(git rev-parse --show-toplevel)" || exit 1
    # Resolved on PATH (#69): a hard-coded path under $HOME missed the qlty mise installs.
    if command -v qlty &> /dev/null; then
        qlty metrics --all --sort lcom --quiet 2>&1 | perl .just/perl/parse-qlty-metrics.pl lcom || true
    else
        echo "SKIPPED: qlty missing (LCOM not measured)"
    fi

# Check file length violations (LOC = Lines of Code, no comments/blanks)
_check-file-length:
    #!/bin/bash
    cd "$(git rev-parse --show-toplevel)" || exit 1
    # Raw lines, not qlty's code-LOC column, and no dependency on qlty being
    # installed -- the old check was skipped entirely when it was not (S-78).
    perl .just/perl/check-file-length.pl

# Check directory organization (max files per directory)
_check-directory-size:
    #!/bin/bash
    cd "$(git rev-parse --show-toplevel)" || exit 1
    # `net` and `crates` are find roots too, or their crates report zero and look green.
    find src web net crates -type f \( -name "*.rs" -o -name "*.ts" \) -not -path "*/node_modules/*" -not -path "*/target/*" -not -name "mod.rs" 2>/dev/null | perl .just/perl/parse-directory-size.pl || true
