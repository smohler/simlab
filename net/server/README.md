# Server (`netserver`)

The fleet's task queue: per-device FIFO queues the host fills and the devices drain.

## Routes

The whole API, and every route has a caller in the running fleet:

- `GET /health` - readiness probe and the devices' `wait-deps` initContainer.
- `POST /tasks/submit/batch` - the host (`crates/engine/src/transport/cloud/`) queues a round of tasks.
- `GET /tasks/{id}/status` - the host polls each task's outcome.
- `GET /tasks/poll?device_id=X` - a device takes its next task.
- `POST /tasks/{id}/complete`, `POST /tasks/{id}/fail` - a device reports the outcome. Only a
  task this server assigned is accepted (S-147). Retrying a failure is the host's job.

Every transition is also stamped into the state service (`DATABASE_URL`, `BACKEND=postgres`).

## Configuration

- `PORT` - API port (default 8080; the fleet sets 8000).
- `BIND_ADDRESS` / `HTTPS_ADDR` - listen address (default `0.0.0.0:<PORT>`).
- `DATABASE_URL` - the state service. Unset means a volatile in-memory store that persists
  no stamps (tests only).
