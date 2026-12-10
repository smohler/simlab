# Client

Device simulation and task execution with polling loop.

## Purpose

Simulates lab equipment by polling for tasks, executing operations, and reporting results via callbacks.

## Key Components

- **Polling Loop** - Requests work from server every 1s
- **Task Executor** - Simulates operation execution (may fail/timeout)
- **Callback Reporter** - Reports completion/failure to server
- **Capability Registration** - Declares supported operations

## Execution Flow

```
Poll → Receive Task → Execute (90% success) → Report Status → Poll
```

## Quick Start

```bash
cargo run -p client --bin client
```

## Configuration

**Environment Variables:**
- `SERVER_URL` - Server endpoint (default: http://localhost:8080)
- `CLIENT_ID` - Unique device ID (default: `unknown`)
- `POLL_INTERVAL_MS` - Polling frequency (default: 1000)
- `DEVICE_OPERATIONS` - Supported ops (comma-separated)
- `FAIL_RATE` - Failure injection rate 0.0-1.0 (default: 0.0)

```bash
CLIENT_ID="device-1" SERVER_URL=http://server:8080 cargo run -p client
```

**Pool mode** (the Kubernetes fleet) is selected by `DEVICES_FILE`, a `devices.json` array of
`{id, device_type, operations, seed}`. It also needs `POD_NAME` (`devices-<ordinal>`) and
`DEVICES_PER_POD` (K). The process runs devices `[ord*K, ord*K+K)` concurrently, each with its
own heartbeat file `/tmp/heartbeat-<id>`. A missing variable, a bad ordinal or an empty slice
exits with code 2. Without `DEVICES_FILE`, one device is read from `CLIENT_ID` /
`DEVICE_TYPE` / `DEVICE_OPERATIONS` / `SEED` (heartbeat `/tmp/heartbeat`).

`client --probe` is the exec readiness/liveness check: exit 0 when every device's heartbeat
is under 12 s old, 1 if any is stale (ids on stderr), 2 on a config error.

Registration (`POST /clients` + `PUT /clients/<id>/capabilities`) is retried as a pair with
250 ms..5 s backoff, and the session starts only once both succeed.

## Trait Opportunities

1. **DeviceDriver** - Real hardware integration (Tecan, ThermoFisher, etc.)
2. **ExecutionStrategy** - Batch operations, optimize movements
3. **ErrorSimulation** - Configurable failure modes for testing

See [Root README](../README.md) for details.
