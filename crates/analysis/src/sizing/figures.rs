//! What a row says of its run.

use crate::engine::{Deadlines, ResultTimes, Results};

/// Which figures a front end puts first; it changes no figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    Throughput,
    TimeToResult,
}

/// Times are minutes. Results run from submission to finish; `finish` is when the last one did.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Figures {
    pub experiments: usize,
    /// `Results.execution_efficiency`, 0-100.
    pub execution_efficiency: f64,
    /// Busy share of every instrument's minutes, 0-100 (`Results.facility_utilization`).
    pub utilization: f64,
    /// The geometric mean of those two: the system curve's third line.
    pub system_efficiency: f64,
    pub finish: f64,
    pub avg_result_time: f64,
    pub p90_result_time: f64,
    /// The share of the average spent waiting, 0-100: for storage room, then for instruments.
    pub waiting: f64,
    /// Of the average, the minutes an experiment spent with the lab closed and none of its plates
    /// at work (`closed.rs`): waiting for people, which no further instrument shortens. 0 round the
    /// clock.
    pub closed_wait: f64,
    /// Against the due times the person gave.
    pub deadlines: Deadlines,
    /// The share of each stated window met, 0-100: the deadlines', and each named step's visits
    /// done inside their windows (issue #32). Empty when the work states none.
    pub on_time: Vec<OnTime>,
}

/// One window's share met: "deadlines", or a named step.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct OnTime {
    pub name: String,
    pub pct: f64,
}

/// The deadlines' share met, then each named step's share on time.
fn on_time(r: &Results) -> Vec<OnTime> {
    let d = r.deadlines;
    let deadlines = (d.with > 0).then(|| OnTime { name: "deadlines".into(), pct: 100.0 * d.met as f64 / d.with as f64 });
    let steps = r.by_step.iter().filter(|s| s.visits > 0).map(|s| OnTime { name: s.name.clone(), pct: 100.0 * s.on_time as f64 / s.visits as f64 });
    deadlines.into_iter().chain(steps).collect()
}

impl Figures {
    pub(super) fn of(r: &Results) -> Self {
        let t = ResultTimes::of(&r.experiments);
        Self {
            experiments: r.total,
            execution_efficiency: r.execution_efficiency,
            utilization: r.facility_utilization,
            system_efficiency: r.system_efficiency,
            finish: r.sim_span,
            avg_result_time: t.avg,
            p90_result_time: t.p90,
            waiting: if t.avg > 0.0 { 100.0 * t.wait / t.avg } else { 0.0 },
            closed_wait: super::closed::closed_wait(r),
            deadlines: r.deadlines,
            on_time: on_time(r),
        }
    }
}
