//! The most a run may be asked for (issue #62). Every field that sizes a run has a ceiling, so
//! no request to `/api/simulate` (or the wasm entry, or a parameters file) can ask for a week
//! that allocates until the process aborts: the facility graph is fully connected, so memory is
//! quadratic in instruments, and every visit is a recorded stamp.
//!
//! The ceilings are sized from what the page already sends elsewhere
//! (`web/apps/render/computeroute.ts`): past 8 000 experiments, 400 instruments or 200 000
//! visits the browser hands a run to the server, so each figure here is well above those (the
//! visit ceiling is 50 times the browser's, 12 times the profiling workload's), and below what
//! a laptop can hold. A figure past one is refused by name, never clamped.

use super::types::Parameters;

/// The most experiments a run's arrivals may hold: the aperiodic ones plus every periodic
/// stream's recurrences. The same figure an experiment file may stand for.
pub const MOST_EXPERIMENTS: usize = 1_000_000;
/// The most instruments a facility may hold, random layout (`bpa_num * ipb_num`) or declared.
pub const MOST_INSTRUMENTS: usize = lab_manifest::MOST_INSTRUMENTS;
/// The most plates one experiment may carry (`samples_max`).
pub const MOST_PLATES: usize = 10_000;
/// The most steps one experiment may hold (`steps_max`; a step index is a `u16`).
pub const MOST_STEPS: usize = 60_000;
/// The most plate-visits a week may ask for: experiments x plates x steps, at their maxima.
pub const MOST_VISITS: usize = 10_000_000;
/// The longest window, in minutes: a year.
pub const MOST_MINUTES: f64 = 525_600.0;
/// The most plates one storage instrument may hold (`storage_capacity`).
pub const MOST_SLOTS: usize = lab_manifest::MOST_HOLDS;

impl Parameters {
    /// Every ceiling the WORK is under, on any facility. A declared lab replaces the random
    /// layout, so it checks this and not [`Parameters::check_layout_size`].
    pub fn check_sizes(&self) -> Result<(), String> {
        self.check_frame()?;
        self.check_work()
    }

    /// The ceilings an experiment FILE still runs under: storage and the window. The file
    /// replaces `total_experiments`, `samples_max` and `steps_max`, and its own ceilings
    /// (`protocol::counts::total`) apply to what it asks for instead.
    pub fn check_frame(&self) -> Result<(), String> {
        at_most("storage_capacity", self.storage_capacity, MOST_SLOTS)?;
        self.check_window()
    }

    fn check_work(&self) -> Result<(), String> {
        at_most("samples_max", self.samples_max, MOST_PLATES)?;
        at_most("steps_max", self.steps_max, MOST_STEPS)?;
        const ARRIVALS: &str = "total_experiments + periodic arrivals";
        let arrivals = self.most_arrivals().ok_or_else(|| too_many(ARRIVALS, "", MOST_EXPERIMENTS))?;
        at_most(ARRIVALS, arrivals, MOST_EXPERIMENTS)?;
        let visits = arrivals.saturating_mul(self.samples_max).saturating_mul(self.steps_max);
        at_most("experiments x samples_max x steps_max", visits, MOST_VISITS)
    }

    /// The random layout's size: `bpa_num * ipb_num` instruments, computed without wrapping.
    pub fn check_layout_size(&self) -> Result<(), String> {
        let total = self.bpa_num.saturating_mul(self.ipb_num);
        at_most("bpa_num * ipb_num", total, MOST_INSTRUMENTS)
    }

    fn check_window(&self) -> Result<(), String> {
        let Some(t) = self.sim_duration else { return Ok(()) };
        if t > 0.0 && t <= MOST_MINUTES {
            return Ok(());
        }
        Err(format!("sim_duration = {t} must be more than 0 and at most {MOST_MINUTES} minutes (a year)"))
    }

    /// The aperiodic experiments plus each periodic stream's recurrences over the window, or
    /// `None` when the count does not fit a `usize`.
    fn most_arrivals(&self) -> Option<usize> {
        if self.periodic_experiments == 0 || self.periodic_period <= 0.0 {
            return Some(self.total_experiments);
        }
        let each = (self.duration() / self.periodic_period).ceil();
        let periodic = (each.is_finite() && each < MOST_EXPERIMENTS as f64).then_some(each as usize)?;
        self.periodic_experiments.checked_mul(periodic)?.checked_add(self.total_experiments)
    }
}

fn at_most(name: &str, value: usize, most: usize) -> Result<(), String> {
    if value <= most { Ok(()) } else { Err(too_many(name, &format!(" = {value}"), most)) }
}

fn too_many(name: &str, value: &str, most: usize) -> String {
    format!("{name}{value} is more than a run can hold; the most is {most}")
}
