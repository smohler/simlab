# Shared

The types and clients the fleet's crates (`server`, `client`, `database`, `bridge`) and the
host's `cloud` transport share.

## Modules

- **`communication/https/`** - the devices' transport: HTTP polling against the queue. The
  only transport; the NATS and ThinNats ones were deleted.
- **`communication/task_queue/`** - `TaskAssignment` (the wire type the host submits) and
  the per-device in-memory queue the server holds.
- **`communication/messages/`** - the device-side message vocabulary.
- **`models/`** - `LabConfig`, `Operation`, the workflow DSL and graph (`netbridge` encodes
  into these), task status and `Stamp`, device state (`statedb.rs`).
- **`db_client.rs`** - HTTP client for the state service.
- **`liveness.rs`** - device heartbeats.
- **`support/`** - logging init and config defaults (`shared::config::*`).

The `traits/` hierarchy (communication, orchestrator, scheduler, device, processing, state
and workflow traits) had no implementor or caller in the fleet and was deleted.
