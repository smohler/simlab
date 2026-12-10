# Security policy

## Reporting a vulnerability

Please report a vulnerability privately, through GitHub's private vulnerability reporting: the repository's **Security** tab, then **Report a vulnerability** (<https://github.com/smohler/simlab/security/advisories/new>). Do not open a public issue, pull request or discussion for it, and do not put the details in the page's "Report a bug" dialog: that dialog prefills a PUBLIC issue.

Say what you found, how to reproduce it, and which commit you tested. You will get an answer in the advisory thread; a fix is made in a private fork of the advisory and published with it.

## Supported versions

simlab has no releases yet. Only the latest commit on `main` is supported, and a fix lands there.

## Threat model

simlab is a simulator that runs on the machine of the person using it. Read the boundaries below before reporting: a behaviour this section states as a choice is not a vulnerability, but a way around one of the defences it lists is.

### The server and the desktop app

The HTTP server (`server`, port 3030) and the desktop app (the same routes, in-process, on an ephemeral port) have **no login, by design**. Their defence is that nothing but this machine can reach them:

- Both bind to loopback (`127.0.0.1`) only. The server refuses to launch on any other address unless `SIMLAB_ALLOW_HOSTS` names the hosts it is to answer to; that variable is the explicit opt-in to exposing it, and whoever sets it owns the consequences, since the routes include `/api/deploy`, which drives Docker.
- Every request whose `Host` is not `127.0.0.1`, `localhost` or `[::1]` on the bound port (or a host named in `SIMLAB_ALLOW_HOSTS`) is answered 403 before any route runs, which closes DNS rebinding.
- No route answers a CORS preflight, so a cross-origin page cannot send the JSON every POST route takes.
- `/api/console` (the process's own printed lines) and `/api/progress` answer a loopback peer only, and nobody at all once `SIMLAB_ALLOW_HOSTS` is set, because behind a reverse proxy every request arrives from loopback.
- Every response carries a Content-Security-Policy (`default-src 'self'`, no inline script) and `X-Content-Type-Options: nosniff`; the desktop window states the same policy. Only the built page files are served, never the source tree.
- Every input that sizes a run has a ceiling and is refused by name past it (experiments, instruments, plates, visits, the simulated span); at most 4 runs go at once, a local run is answered after 600 s, and a JSON body is at most 64 MiB.

In scope: anything that lets a web page, another machine, or a crafted experiment or lab file get past one of these, read what they keep local, or run code. Out of scope: what a person who already runs code on the machine can do, and the consequences of setting `SIMLAB_ALLOW_HOSTS` to expose the server.

### The "Report a bug" dialog

The dialog builds a link to a prefilled GitHub issue; nothing is sent until the person submits it on GitHub, and the preview shows exactly what the link carries. Before that, it takes out emails, absolute file paths, non-loopback addresses and hosts, and machine names. A way to get personal data past that redaction into the link is in scope.

### The fleet (`--fidelity cloud`, `--deploy`)

The fleet is a **local emulator for development, not a deployment**, and is meant to run on a machine and network you trust. Its exposure is stated in the README's ["What the fleet exposes"](README.md#what-the-fleet-exposes); in short:

- Floci (the AWS emulator) runs as root with the Docker socket mounted, because it starts the cluster and database containers itself.
- Floci publishes the k3s API on `0.0.0.0:6500` (client certificates still required). simlab's own publishes are on loopback only.
- The queue server and the state service have no authentication.
- The credentials in the code (`test`/`test`, `simlab-local`) are emulator dummies, not secrets.
- simlab's images run as an unprivileged user, uid 10001.

These are stated choices, not vulnerabilities. A simlab change that publishes a fleet port beyond loopback, or runs an image as root, is in scope.

### What simlab does not do

Nothing in simlab talks to a real instrument or a real lab: the fleet's devices only wait out each step's duration. Nothing takes in outside events.
