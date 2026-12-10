# Database (`database`)

The fleet's state service: device registrations, device states, capabilities, liveness
heartbeats, and the per-task stamps that are a cloud run's durable record.

## Backend

Postgres, the only one (`BACKEND=postgres`, the default; `POSTGRES_URL` from the
`simlab-db` Secret, an RDS instance on Floci). `BACKEND` (or the older `DB_BACKEND`) naming
anything else aborts startup by name. The route tests run docker-free against
`InMemoryBackend`, a test-only fake that refuses stamps by name. SQLite, in-memory and
SurrealDB were runtime backends once, all deleted.

The postgres round-trip tests run only with `TEST_POSTGRES_URL` set (see
`src/backends/postgres_test.rs`).

## Routes

- `GET /health`
- `POST /clients`, `PUT /clients/{id}/capabilities` - a device registers (`net/client`).
- `PUT /clients/{id}/state` - device and queue report device state.
- `PUT /clients/{id}/heartbeat` - a device's liveness report.
- `POST /stamps` - the queue stamps each task transition.
- `GET /workflows`, `GET /workflows/{id}/stamps` - `netbridge` archives a fleet's runs.

## Configuration

- `PORT` (default 9090), `BIND_ADDRESS` (default `0.0.0.0`).
- `POSTGRES_MAX_CONNECTIONS` (default 10).
