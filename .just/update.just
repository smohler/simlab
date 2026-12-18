# Rebuild what you use and put it live.

# CLI, web page and desktop app
all: cli web app

# Rebuild the CLI, with the CP-SAT planner (needs OR-tools)
cli:
    @just build::cli-cpsat

# Rebuild the page and server, and restart it on :3030 in the background
web:
    #!/bin/bash
    set -e
    cd "$(git rev-parse --show-toplevel)"
    just build::server
    just build::web
    just run::stop
    nohup ./target/release/server > /tmp/simlab-server.log 2>&1 &
    for _ in $(seq 30); do curl -sf http://localhost:3030/health >/dev/null && { echo "Live: http://localhost:3030"; exit 0; }; sleep 0.5; done
    echo "The server did not start: see /tmp/simlab-server.log"
    exit 1

# Rebuild the desktop app (with CP-SAT, OR-tools bundled) and install it in /Applications (macOS only)
app:
    #!/bin/bash
    set -e
    cd "$(git rev-parse --show-toplevel)"
    just build::app
    APP=/Applications/simlab.app
    if pgrep -f "$APP/Contents/MacOS" >/dev/null; then
        osascript -e 'tell application "simlab" to quit'
        for _ in $(seq 20); do pgrep -f "$APP/Contents/MacOS" >/dev/null || break; sleep 0.5; done
    fi
    rm -rf "$APP"
    ditto target/release/bundle/macos/simlab.app "$APP"
    echo "Installed: $APP"
