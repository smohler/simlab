//! How a declared instrument OPERATES (issues #25-#29), read off its manifest entry: its own
//! hours, and whether it starts only what it can finish within them. A statistical node, and a
//! lab node that states none of it, carries the default and runs exactly as before.

use lab_manifest::Instrument;

use crate::distributions::TimingDistribution;
use crate::parameters::Hours;

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct NodeOps {
    /// Its own hours, in place of the lab's (issue #25).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours: Option<Hours>,
    /// A step starts only if its planned minutes end within the hours.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub finish_in_hours: bool,
    /// Its own chance of failing a step, in place of the run's `fail_rate` (issue #29).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fail_rate: Option<f64>,
    /// Mean minutes of calendar time between breakdowns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mtbf: Option<f64>,
    /// Minutes a failure keeps it down, in place of the run's `downtime`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repair: Option<TimingDistribution>,
    /// A preparation paid before a run when none is good (issue #26).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setup: Option<lab_manifest::Setup>,
    /// Items of different experiments one run takes together; 1 when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch: Option<usize>,
    /// Minutes an under-full batch waits to fill (issue #41).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub batch_wait: Option<f64>,
    /// Minutes of attended work at the start (`load`) and end (`unload`) of each run (#28).
    #[serde(skip_serializing_if = "is_zero")]
    pub load: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub unload: f64,
    /// Its bench's zone (issue #30): only an experiment of that zone, or of none, uses it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
    /// Which copy of its zone it is on, from 1, when the zone is built more than once
    /// (`[[zone]] copies`, `copies.rs`); `None` on a zone built once and in no zone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copy: Option<u16>,
    /// Plates it holds, a storage instrument's own capacity (issue #37).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holds: Option<usize>,
    /// Plates that may wait beside it (`stack`, `lab_manifest::carry`); `None`: any number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stack: Option<usize>,
    /// Its plate hotel (`hotel`, `lab_manifest::carry`); `None`: it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hotel: Option<Hotel>,
}

/// A plate hotel beside an instrument: its slots, and the minutes one move of its arm takes.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Hotel {
    pub slots: usize,
    pub arm: f64,
}

impl Hotel {
    fn of(inst: &Instrument) -> Option<Self> {
        Some(Self { slots: inst.hotel?, arm: inst.hotel_arm.unwrap_or(lab_manifest::DEFAULT_HOTEL_ARM) })
    }
}

impl NodeOps {
    /// Whether it follows the lab's hours: it states none of its own and need not finish in them.
    /// Such an instrument runs on after hours for an experiment already under way, as the lab's
    /// automation does; one with hours of its own keeps them for every experiment.
    pub fn keeps_lab_hours(&self) -> bool {
        self.hours.is_none() && !self.finish_in_hours
    }

    /// The hours a step may start in here, given the lab's: for an experiment under way on an
    /// instrument that keeps the lab's hours, none (round the clock); else its own, or the lab's.
    pub fn start_hours(&self, lab: Hours, under_way: bool) -> Hours {
        if under_way && self.keeps_lab_hours() { Hours::default() } else { self.hours.unwrap_or(lab) }
    }
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

/// The operators on shift (`[operators]`, issue #28): how many, and their hours (absent: the lab's).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Crew {
    pub count: usize,
    pub hours: Option<Hours>,
}

impl Crew {
    pub fn of(o: &lab_manifest::Operators) -> Self {
        Self { count: o.count, hours: o.hours.as_deref().map(hours_of) }
    }
}

/// Validated `"HH:MM-HH:MM"` as `Hours`.
pub(super) fn hours_of(text: &str) -> Hours {
    let (open, close) = lab_manifest::parse_hours(text).expect("validated with the manifest");
    Hours::of(open, close)
}

impl NodeOps {
    pub fn is_default(&self) -> bool {
        let plain = self.hours.is_none() && !self.finish_in_hours && self.repair.is_none() && self.setup.is_none();
        plain && self.fail_rate.is_none() && self.mtbf.is_none() && self.batch.is_none() && self.batch_wait.is_none() && self.load == 0.0 && self.unload == 0.0 && self.zone.is_none() && self.copy.is_none() && self.holds.is_none() && self.stack.is_none() && self.hotel.is_none()
    }

    /// The instrument's manifest entry, already validated (`lab_manifest::parse`).
    pub fn of(inst: &Instrument) -> Self {
        let hours = inst.hours.as_deref().map(hours_of);
        let repair = inst.repair.as_ref().map(super::lab::distribution);
        let (setup, batch, load, unload) = (inst.setup.clone(), inst.batch, inst.load.unwrap_or(0.0), inst.unload.unwrap_or(0.0));
        Self { hours, finish_in_hours: inst.finish_in_hours, fail_rate: inst.fail_rate, mtbf: inst.mtbf, repair, setup, batch, batch_wait: inst.batch_wait, load, unload, zone: None, copy: None, holds: inst.holds, stack: inst.stack, hotel: Hotel::of(inst) }
    }

    /// May an experiment of `zone` use this instrument? Every one may use an instrument in no
    /// zone, and an experiment in no zone may use any.
    pub fn admits(&self, zone: Option<&str>) -> bool {
        match (self.zone.as_deref(), zone) {
            (Some(own), Some(wanted)) => own == wanted,
            _ => true,
        }
    }

    /// Its chance of failing a step: its own, else none when it fails by the clock, else `run`'s.
    pub fn step_fail_rate(&self, run: f64) -> f64 {
        self.fail_rate.unwrap_or(if self.mtbf.is_some() { 0.0 } else { run })
    }
}
