# ONE image for the whole Kubernetes fleet: `netserver` (the queue), `database` (the state
# service) and `client` (every device). Build context = the REPO ROOT:
#
#   docker build -f deploy/fleet.Dockerfile -t simlab-fleet:local .
#
# Why one image. It replaced `client.Dockerfile`, `server.Dockerfile` and `database.Dockerfile`
# (deleted with the compose fleet), and that fleet's ten `simlab-client-N` images, which were
# ten copies of ONE binary told apart only by env. Kubernetes names the command per container
# (`command: [database]`, `[netserver]`, `[client]`), so the only thing three images bought was
# three cold compiles of the same dependency graph. One `cargo build` with three `-p` flags
# compiles the shared deps (tokio, axum, reqwest, sqlx, ...) ONCE.
#
# No ENTRYPOINT and no CMD, on purpose: every user names its command. The manifest does
# (above), the initContainer runs `sh -c "until curl ..."`, and the queue relay runs
# `--entrypoint socat`. A default command would only ever be the wrong one for two of the
# three. `netserver` keeps its real name; it is no longer renamed to `server` on the way in.
#
# The rest is carried over from `database.Dockerfile` (deleted; see its history), because
# each rule is load-bearing and pinned by `net/bridge/src/cluster/imagetests.rs`:
#
# - Context = repo root. The crates are members of the ROOT workspace, so `/Cargo.toml` and
#   `/Cargo.lock` are the only manifest and lock they have. The old `net/` context saw
#   neither, re-resolved everything from crates.io at build time, and one morning took a
#   `tinyvec 1.13.0` that does not compile. Never fabricate a manifest or stub crates.
# - `--locked` is the point of that move. Without it a resolve that happens to work is
#   indistinguishable from one pinned to the lock the host tested.
# - `-p <package>` per binary is mandatory: root `workspace_default_members` is `[simlab]`
#   (implicit), so a bare `--bin database` fails with `no bin target named 'database' in
#   default-run packages`.
# - `rust:bookworm` + `debian:bookworm-slim`, pinned as a PAIR. glibc is forward- but not
#   backward-compatible; `rust:latest` floated to trixie (glibc 2.41) while the runtime was
#   bookworm (2.36), and anything with a C shim then dies at exec naming glibc, not this
#   file. Do not "fix" it by moving only the runtime.
# - The root `.dockerignore` is mandatory: without it `COPY . .` ships a 1.2 GB `target/`.
#
# Cache mounts (BuildKit, the Docker Desktop default). `COPY . .` takes the whole root, so
# ANY source edit, host-side `src/` and `tests/` included, invalidates the build layer, and
# `--docker` builds on every bring-up. Without a persistent `CARGO_TARGET_DIR` each of those
# was a ~25 min cold compile; with one it is incremental. The target lives in the cache, not
# the layer, so the three binaries are copied out to `target/release/` for the runtime stage.
# `just build::clean` drops the stale layers and keeps this cache.
#
# `JOBS` exists because the Docker Desktop VM is 4 GB: an unbounded `-j` links three release
# binaries at once and can be OOM-killed (exit 137). Retry with `--build-arg JOBS=2`.
#
# Runtime packages: `ca-certificates` + `libssl3` for the TLS clients; `curl` for the
# devices' `wait-deps` initContainer and the live stamps read (`kubectl exec deploy/database
# -- curl`); `socat` for the `simlab-queue` relay. `ldd` on each binary in the built image
# confirms nothing else is needed (nothing `not found`).
FROM rust:bookworm AS builder

# No debuginfo, stripped: `profile.release` keeps `debug = 1` for flamegraphs on the laptop,
# which nothing in a container uses. It made every binary, the cached target and the layer
# each rebuild leaves behind several times larger.
ENV CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_PROFILE_RELEASE_STRIP=true

WORKDIR /app
COPY . .

ARG JOBS=4
RUN --mount=type=cache,id=simlab-fleet-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=simlab-fleet-target,target=/cache/target \
    CARGO_TARGET_DIR=/cache/target cargo build --release --locked -j ${JOBS} -p server --bin netserver -p database --bin database -p client --bin client \
    && mkdir -p target/release \
    && cp /cache/target/release/netserver /cache/target/release/database /cache/target/release/client target/release/

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libssl3 curl socat && rm -rf /var/lib/apt/lists/* && ldconfig

COPY --from=builder /app/target/release/netserver /usr/local/bin/netserver
COPY --from=builder /app/target/release/database /usr/local/bin/database
COPY --from=builder /app/target/release/client /usr/local/bin/client

# Non-root, by a fixed NUMERIC id so Kubernetes can check it (`runAsNonRoot` refuses a name it
# cannot resolve). Nothing here needs root: the queue (8000), the state service (9090) and the
# relay's socat (8000) all listen above 1024, the devices read `devices.json` from a read-only
# mount, and every file any of the three writes (heartbeats, client metrics) is under `/tmp`.
RUN groupadd --gid 10001 simlab \
    && useradd --uid 10001 --gid 10001 --home-dir /nonexistent --no-create-home --shell /usr/sbin/nologin simlab
USER 10001:10001

EXPOSE 8000 9090
