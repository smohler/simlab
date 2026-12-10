#!/usr/bin/env bash
# macOS only. Builds the desktop app (simlab.app) from the repo root. The overlay config makes Tauri run
# `just build::web` first and bundle only the built web files; the `cloud` feature gives the app the
# same fleet transport as `just run::web`. Tauri's CLI is pinned to the 2.11 line, which the
# crate's `tauri` dependency matches, and is fetched by bunx rather than installed.
set -euo pipefail
# The app serves its own page, so it is never the static (no-server) build (web/lib/staticmode.ts).
unset SIMLAB_STATIC
cd "$(git rev-parse --show-toplevel)"
cd crates/desktop
bunx @tauri-apps/cli@2.11.5 build --config tauri.bundle.conf.json --features cloud
echo "Built: $(cd ../.. && pwd)/target/release/bundle/macos/simlab.app"
