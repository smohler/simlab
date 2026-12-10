// The walk-pinning tests (clockctx, routedid, shape, charsnap, refusal, denominator, retrieval,
// batching, origin, sync, and their helpers) went with the old walk in rebuild slice 5b: the
// event core's own tests (`engine/core/tests/`) and the `tests/it/metrics/` invariants cover what
// they pinned. `work.rs` tests the plan layer, which stays.
mod work;
mod parks;
mod execwait;
