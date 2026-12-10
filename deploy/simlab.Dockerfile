# The HOST engine, containerized (S-101b) — so a day-long run outlives the terminal that
# started it. Everything above `deploy/` applies here too: the context is the repo root,
# `--locked` pins the lockfile the host tested, and `-p simlab` is mandatory because
# `workspace_default_members` is `[simlab]` implicitly.
#
# This is the one image that is NOT a `net/` crate. It is the simulator itself: the graph,
# the 30 schedulers, the demand and the engine loop, submitting over HTTP to the device
# containers exactly as the laptop-side binary does. Authority does not move — the fleet
# still self-drives nothing (user, 2026-09-03) — only the process's location does.
#
# `--no-default-features --features cloud` is deliberate, not thrift: `server` pulls Rocket
# to serve a web UI nothing here reaches. `cloud` is the ONE feature this binary needs, and it
# is the one a default build must never have.
#
# No docker socket, no kubeconfig, no `netbridge`. `SIMLAB_QUEUE` is set on the Job, so
# `fidelity::deployed` returns it without probing and the run goes straight to `queue::run`,
# which is pure HTTP. A container that could bring a fleet up would be a container that could
# tear this one down.
# `rust:bookworm`, NOT `rust:latest` like the other seven, and the difference is load-bearing:
# `rust:latest` moved to Debian 13 (trixie, glibc 2.41), the runtime below is bookworm (2.36),
# and a binary built against the newer glibc dies at exec with `GLIBC_2.39 not found` — MEASURED
# 2026-09-06, that is exactly how this image failed its first live run. `rust:bookworm` tracks
# the current Rust ON bookworm, so the builder and the runtime cannot drift apart while the
# other seven remain one `docker builder prune` away from the same failure.
FROM rust:bookworm AS builder

# No debuginfo, stripped: `profile.release` keeps `debug = 1` for flamegraphs on the laptop,
# which nothing in a container uses. It made every binary, the cached target and the layer
# each rebuild leaves behind several times larger.
ENV CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_RELEASE_STRIP=true

WORKDIR /app
COPY . .

# Cache mounts for the same reason `fleet.Dockerfile` has them: `COPY . .` busts the layer on
# any edit, and without a persistent target every detach after an edit is a cold compile.
ARG JOBS=4
RUN --mount=type=cache,id=simlab-host-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=simlab-host-target,target=/cache/target \
    CARGO_TARGET_DIR=/cache/target cargo build --release --locked -j ${JOBS} -p simlab --bin simlab --no-default-features --features cloud \
    && mkdir -p target/release && cp /cache/target/release/simlab target/release/

FROM debian:bookworm-slim
# `bash` for the `pipefail` the service's entrypoint needs — dash has no `-o pipefail`, and
# without it `simlab ... | tee` would exit 0 on a failed run.
#
# `libfontconfig1` (which pulls `libfreetype6`) is not optional and not a plotting nicety: the
# `plotters` dependency behind `--plot` is NOT feature-gated, so it links into even this
# `--no-default-features` binary, and without the library the loader kills the process before
# `main` — a run that never starts, with a message about fonts. MEASURED 2026-09-06.
RUN apt-get update \
    && apt-get install -y ca-certificates bash libfontconfig1 \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/simlab /usr/local/bin/simlab

# Non-root, by a fixed NUMERIC id (the same one as `fleet.Dockerfile`) so Kubernetes can check
# it. The engine binds nothing and writes only under its working directory, /tmp (the policy
# file), so it needs no privilege; HOME is /tmp too, so a HOME-relative path stays writable.
RUN groupadd --gid 10001 simlab \
    && useradd --uid 10001 --gid 10001 --home-dir /tmp --no-create-home --shell /usr/sbin/nologin simlab
USER 10001:10001

# The `simlab-host` Job (`net/bridge/src/cluster/host.rs`) mounts its params ConfigMap at
# /etc/simlab-host and runs in /tmp; the report is the pod's log.
WORKDIR /tmp

ENTRYPOINT ["simlab"]
