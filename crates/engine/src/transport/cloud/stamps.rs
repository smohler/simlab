//! The pure half of `Cloud`: what a device SAYS becomes what the walk needs, with no
//! socket in sight. Split out of `cloud.rs` at S-39 for the file-length limit —
//! behavior-preserving, every function moved verbatim. `cloud.rs` keeps the struct and
//! the two HTTP calls; this file keeps the conversions, so both fit and the arithmetic
//! is testable without a stub queue.
//!
//! Free functions taking `(epoch, time_factor)` rather than methods: nothing here needs
//! a client, a server address or a task counter.

use crate::transport::{Completion, Operation, device_id};
use crate::graph::{NodeCapacity, NodeDuration, NodeTraits};
use chrono::{DateTime, Utc};
use shared::models::workflow::status::TaskResult;
use std::time::Duration;

/// `arrival` is the dot's own timeline, `idle` the wait the FLEET imposed before starting,
/// `departure` its finish. The DURATION the device reported survives a clock disagreement,
/// not the instant: `end.max(arrival)` returned `arrival` whenever the device's window
/// converted to at-or-before it, and demonstrated work became a ZERO-LENGTH visit.
pub(super) fn completion(
    epoch: DateTime<Utc>,
    factor: f64,
    report: &TaskResult,
    op: Operation,
) -> Result<Completion, String> {
    let start = minutes(epoch, factor, report, report.started_at.as_deref(), "started_at")?;
    let end = minutes(epoch, factor, report, report.completed_at.as_deref(), "completed_at")?;
    let arrival = op.earliest_start + op.transit;
    let idle = (start - arrival).max(0.0);
    Ok(Completion { arrival, departure: arrival + idle + (end - start).max(0.0), idle })
}

/// One RFC3339 stamp -> simulated minutes since `epoch`. A non-positive scale is
/// refused rather than divided by: `Real` may degenerate to virtual time, but a wire
/// stamp has no virtual reading to fall back on.
fn minutes(
    epoch: DateTime<Utc>,
    factor: f64,
    report: &TaskResult,
    stamp: Option<&str>,
    field: &str,
) -> Result<f64, String> {
    let id = &report.task_id;
    if factor.is_nan() || factor <= 0.0 {
        return Err(format!("task {id}: --time-factor {factor} cannot scale a device stamp"));
    }
    let stamp = stamp.ok_or_else(|| format!("task {id} completed without a {field}"))?;
    let when = DateTime::parse_from_rfc3339(stamp)
        .map_err(|e| format!("task {id}: {field} '{stamp}' is not RFC3339: {e}"))?;
    let elapsed = (when.with_timezone(&Utc) - epoch).num_milliseconds() as f64;
    Ok(elapsed / factor)
}

/// The real time the device is expected to spend on the work itself, so patience is
/// measured from the end of the operation and not from its start: at
/// `--time-factor 1000` a 30-minute step legitimately takes 30 real seconds, and a
/// fixed timeout would declare every long operation lost.
pub(super) fn real_cost(op: Operation, time_factor: f64) -> Duration {
    let ms = op.duration * time_factor;
    if ms.is_finite() && ms > 0.0 {
        Duration::from_secs_f64(ms / 1000.0)
    } else {
        Duration::ZERO
    }
}

/// A lost task names the DEVICE, not only the task: it becomes that device's refusal
/// (S-98), so whoever reads
/// the error has to know which container to go look at.
pub(super) fn lost(task_id: &str, op: Operation, patience: Duration) -> String {
    format!(
        "task {task_id} on device {} never answered: gave up after {patience:?}",
        device_id(op.node)
    )
}

/// A failed task carries the device's own reason where it has one. Never a
/// `Completion`: a walk that treated a failure as a visit would report the dot as
/// processed by an instrument that refused it.
pub(super) fn failed(report: &TaskResult) -> String {
    let reason = report.error.as_deref().unwrap_or("no reason reported");
    format!("task {} failed on the fleet: {reason}", report.task_id)
}

/// The durations, in SIMULATED minutes, as a JSON object. Hand-written rather than a
/// struct: `payload` is a `String` on the wire, and one more serde type for three
/// numbers would only be a second place to spell the keys.
pub(super) fn payload(op: &Operation) -> String {
    format!(
        "{{\"duration_min\":{},\"transit_min\":{},\"earliest_start_min\":{}}}",
        op.duration, op.transit, op.earliest_start
    )
}

/// Node traits and the visit's role -> the net operation asked of the device at that node.
/// The host half of `net/bridge/src/lab.rs`'s `CLASS_OPS`, keyed on traits because that is
/// what a graph node carries: storage and trash wait, Single/Long incubates, Multi/Short
/// transfers (a centrifuge, an acoustic dispenser), Multi/Long dispenses (a liquid handler), and
/// Single/Short is a single-plate reader, whose one operation is a read. A disagreement with
/// that table is the silent failure — the task lands on whichever device advertises the op
/// instead, so the run completes on the wrong instrument class.
///
/// A measurement is a ROLE, not a class (#135): a lab names the types that measure, and one
/// may be a Single/Short reader or a Multi/Long stacker reader as well as a Single/Long
/// station. So `Operation::measuring` (set by the walk at the measurement step, S-126) is
/// read before the class and makes the visit a `read` on whatever processing instrument
/// serves it. It used to be read only on single-plate instruments, so a measurement on a
/// stacker reader was posted as `dispense`. The traits alone cannot decide it either way:
/// a Single/Long instrument is both a measurement station and an incubator.
pub(super) fn operation_name(t: NodeTraits, measuring: bool) -> &'static str {
    match t.capacity {
        NodeCapacity::Trash | NodeCapacity::Storage => "wait",
        _ if measuring => "read",
        NodeCapacity::SingleSample => by_duration(t, "read", "incubate"),
        NodeCapacity::MultiSample => by_duration(t, "transfer", "dispense"),
    }
}

fn by_duration(t: NodeTraits, short: &'static str, long: &'static str) -> &'static str {
    match t.duration {
        NodeDuration::ShortDuration => short,
        NodeDuration::LongDuration => long,
    }
}

#[cfg(test)]
#[path = "stampstests.rs"]
mod tests;
