//! The three-way verdict, and the two ways of getting it wrong: calling a slow device stuck,
//! and calling a stuck one idle.

use super::*;

const INTERVAL: u64 = 1_000;
const SILENT_AFTER: u64 = 15_000;

fn beat(reported_ms: u64, last_poll_ms: u64) -> Heartbeat {
    Heartbeat {
        reported_ms,
        poll: Some(PollStatus { last_ms: last_poll_ms, interval_ms: INTERVAL }),
    }
}

/// The whole point of the ticket: a container that is up and talking, whose work loop has
/// stopped, must not read as an idle one. Before S-155 nothing separated these two.
#[test]
fn a_reporting_device_whose_loop_stopped_is_not_idle() {
    let now = 100_000;
    let idle = beat(now - 500, now - 500);
    let stuck = beat(now - 500, now - 60_000);

    assert_eq!(idle.verdict(now, SILENT_AFTER), Liveness::Polling);
    assert_eq!(stuck.verdict(now, SILENT_AFTER), Liveness::Stuck);
}

/// A stopped container stops reporting, and that outranks whatever its last poll said —
/// a device we have not heard from is `Silent` whether or not its final poll looked fresh.
#[test]
fn silence_outranks_a_fresh_looking_poll() {
    let now = 100_000;
    let gone = beat(now - SILENT_AFTER - 1, now - SILENT_AFTER - 1);
    assert_eq!(gone.verdict(now, SILENT_AFTER), Liveness::Silent);
}

/// One slow or skipped poll is not a fault. The boundary is asserted at both sides of itself
/// rather than assumed.
#[test]
fn a_slow_poll_is_not_a_stuck_one() {
    let now = 100_000;
    let bound = REPORT_INTERVAL_MS + 2 * INTERVAL;
    assert_eq!(beat(now, now - bound).verdict(now, SILENT_AFTER), Liveness::Polling);
    assert_eq!(beat(now, now - bound - 1).verdict(now, SILENT_AFTER), Liveness::Stuck);
}

/// The regression the slack exists for: S-119 lets the host poll far faster than the reporter
/// reports, and a tolerance of `2 * interval` alone would call such a device stuck on every
/// read. Asserted at the worst case a healthy device can present — one full reporter cadence
/// of report lag on top of one full poll interval.
#[test]
fn a_device_polling_faster_than_it_reports_is_not_stuck() {
    let now = 100_000;
    let quick = 50;
    let worst_case = REPORT_INTERVAL_MS + quick;
    let healthy = Heartbeat {
        reported_ms: now,
        poll: Some(PollStatus { last_ms: now - worst_case, interval_ms: quick }),
    };
    assert_eq!(healthy.verdict(now, SILENT_AFTER), Liveness::Polling);
}

/// A device that has not polled ONCE is stuck, not polling: `last_ms` 0 is "never", and
/// treating the epoch as a real poll would make every just-started device look healthy.
#[test]
fn a_device_that_never_polled_reads_stuck() {
    let now = 100_000;
    assert_eq!(beat(now, 0).verdict(now, SILENT_AFTER), Liveness::Stuck);
    assert!(!PollStatus { last_ms: 0, interval_ms: INTERVAL }.fresh_at(now));
}

/// A transport that does not poll reports no poll, and that is not a failure — it must not
/// be reported as `Stuck`, which is a claim about a loop this device does not have.
#[test]
fn a_transport_that_does_not_poll_is_not_stuck() {
    let now = 100_000;
    let pushed = Heartbeat { reported_ms: now, poll: None };
    assert_eq!(pushed.verdict(now, SILENT_AFTER), Liveness::Polling);
}

/// The wire spelling is what a reader greps for, so it is pinned rather than derived.
#[test]
fn the_verdict_serializes_as_its_own_name() {
    for v in [Liveness::Polling, Liveness::Stuck, Liveness::Silent] {
        assert_eq!(serde_json::to_string(&v).unwrap(), format!("\"{}\"", v.as_str()));
    }
}

/// `now_ms` is compared against stamps from another process, so it has to be the real epoch
/// and not an uptime. Asserted against a date already past rather than a magic constant.
#[test]
fn now_is_epoch_milliseconds() {
    assert!(now_ms() > 1_700_000_000_000, "not epoch millis: {}", now_ms());
}
