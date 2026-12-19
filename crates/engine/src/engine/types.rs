use crate::paths;

/// One hour of the run, ending at simulated minute `t`: the facility's busy share of that hour
/// alone, whole, by instrument class (in `class_use`'s order) and by type (in `type_use`'s).
#[derive(Debug, Clone, serde::Serialize)]
pub struct MetricSample {
    pub t: f64,
    pub utilization: f64,
    pub classes: Vec<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<f64>,
}

/// Aggregate results from a full simulation run.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Results {
    pub total: usize,
    pub completed: usize,
    pub rerouted: usize,
    pub avg_time: f64,
    pub avg_idle_time: f64,
    pub avg_backlog_time: f64,
    /// Mean minutes from submission to finish, the wait for room at the gate included:
    /// `avg_time + avg_backlog_time`. What a person waiting for a result sees, and what rule
    /// comparisons rank on; `avg_time` alone misses the wait for a workcell, which is all at the gate.
    pub avg_result_time: f64,
    /// A day batch's makespan (`Parameters::day_batch`, issue #75): minutes from its submission to the
    /// last result counted. `None` when the work is not a generated batch, or nothing was counted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub makespan: Option<f64>,
    /// A planned day's plan, beside what happened (issue #83); `None` for a rule deciding as it goes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<super::DayPlan>,
    pub execution_efficiency: f64,
    pub facility_utilization: f64,
    pub system_efficiency: f64,
    pub avg_complexity: f64,
    pub sim_span: f64,
    pub total_instruments: usize,
    pub experiments: Vec<Outcome>,
    pub failures: Vec<paths::Failure>,
    /// Facility utilization hour by hour, whole, by class and by type.
    pub timeline: Vec<MetricSample>,
    /// Calendar prediction error (S-75): the walk's predicted next-free stamps against
    /// the measured ones. Filled by `summarize` after the struct is built, the same way
    /// `timeline` is — both need the assembled run. `None` when no node was used.
    pub calendar_drift: Option<crate::engine::Drift>,
    /// The inputs the rule ranked on that the person did not provide (rebuild slice 3): a
    /// stream the run switched on for it, or a stand-in where one was missing
    /// (`scheduler::inputs::report`). Empty when every input came from the person.
    pub inputs: Vec<crate::scheduler::inputs::Supplied>,
    /// The time-sensitive steps (those declaring `max_wait`, ENGINE_PLAN 1.4) and how many
    /// started later than their `max_wait` after the step became ready (rebuild slice 5b).
    pub time_sensitive: TimeSensitive,
    /// Plate-visits given up on after `MAX_ATTEMPTS` failures in a row (rebuild slice 5b): planned
    /// work NOT performed, counted so a run's record always adds up (`metrics/conservation.rs`).
    pub abandoned: usize,
    /// Plate-visits SKIPPED because they had not started by their step's `expires` (issue #23):
    /// perishable work not performed, by the protocol's own rule. Counted apart from `abandoned`.
    pub expired: usize,
    /// Every instrument breakdown by the clock (`mtbf`, issue #29): which, and down from when to
    /// when. A failure drawn at a step is in `failures`, against the experiment it failed.
    pub breakdowns: Vec<Breakdown>,
    /// The operators on shift and their work (`[operators]`, issue #28); `None` without them.
    pub operators: Option<OperatorUse>,
    /// The carriers and their work (`[[carrier]]`, `carryuse.rs`); `None` without them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carriers: Option<super::carryuse::Carriers>,
    /// Derived experiments (`spawns`, issue #27) that never arrived because a plate of the step
    /// that releases them was not performed. They have no outcome, so neither `total` nor
    /// `completed` counts them.
    pub cancelled: usize,
    /// The minutes not counted at the start (`Parameters::warmup`); 0 when every experiment is.
    /// `experiments` still holds every outcome, so the timetable is the whole run; every figure
    /// (and `completed`) counts only those submitted after it.
    pub warmup: f64,
    /// Each batch instrument's runs and how full they were on average (issue #47): a day-long
    /// run with a few plates is time busy but mostly empty, which `type_use` cannot say.
    pub batch_fill: Vec<BatchFill>,
    /// How the week fared against its deadlines (rebuild slice 7a), whatever the rule: every
    /// run reports it, so a rule that ignores deadlines shows it too.
    pub deadlines: Deadlines,
    /// Busy share of each instrument class the facility holds, in `default_node_types` order
    /// (slice 3): the same merged spans and active span as `facility_utilization`, so the
    /// instrument-weighted mean of `busy_pct` IS `facility_utilization`.
    pub class_use: Vec<ClassUse>,
    /// The same split by instrument type within each class, every instrument in one row, so a
    /// class's rows average to its `class_use`. Empty on a lab that types nothing.
    pub type_use: Vec<TypeUse>,
    /// How each entry of the experiment file fared (`byexperiment.rs`), one row per name; empty on a
    /// generated week.
    pub by_experiment: Vec<super::byexperiment::EntryResult>,
    /// How each NAMED step fared, across every experiment that has it (`bystep.rs`, issue #31).
    pub by_step: Vec<super::bystep::StepResult>,
    /// The hours the lab was staffed (`Parameters::hours`), for a reader of the run.
    pub hours: crate::parameters::Hours,
}

/// The operators over a run: how many, their attended minutes, those as a share of their
/// staffed minutes, and how many times a run or an unload waited for one.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub struct OperatorUse {
    pub count: usize,
    pub busy_minutes: f64,
    pub busy_pct: f64,
    pub waits: usize,
}

/// One batch instrument (`batch = k`): its runs, and their entries over `k` per run, 0-100.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct BatchFill {
    pub node: usize,
    pub name: Option<String>,
    pub runs: usize,
    pub fill_pct: f64,
}

/// One breakdown of an instrument that fails by the clock: down over `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Breakdown {
    pub node: usize,
    pub start: f64,
    pub end: f64,
}

/// One instrument class's utilization: `instruments` of the class, busy `busy_pct` percent of
/// their instrument-minutes over the active span.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ClassUse {
    pub class: String,
    pub instruments: usize,
    pub busy_pct: f64,
}

/// One type's utilization within its class, as [`ClassUse`]; `instrument_type` is `None` for the
/// class's instruments of no type.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct TypeUse {
    pub class: String,
    #[serde(rename = "type")]
    pub instrument_type: Option<String>,
    pub instruments: usize,
    pub busy_pct: f64,
}

/// Deadlines met and missed: `with` experiments carry a deadline, `met` of them finished at or
/// before it, `missed` after it, and `max_lateness` is the worst `finish - deadline` among the
/// missed, in minutes (0 when none is missed). An experiment finishes when its last visit ends.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub struct Deadlines {
    pub with: usize,
    pub met: usize,
    pub missed: usize,
    pub max_lateness: f64,
}

impl Deadlines {
    /// The tally over `outcomes`, each against the deadline its event (by experiment id) carries.
    pub fn of(events: &[crate::demand::DemandEvent], outcomes: &[Outcome]) -> Self {
        let due: std::collections::HashMap<usize, f64> = events.iter().filter_map(|e| e.deadline.map(|d| (e.experiment_id, d))).collect();
        outcomes.iter().filter_map(|o| due.get(&o.path.experiment_id).map(|&d| o.finish - d)).fold(Self::default(), Self::count)
    }

    /// One experiment that finished `lateness` minutes after its deadline (negative: before it).
    pub(super) fn count(mut self, lateness: f64) -> Self {
        self.with += 1;
        if lateness > 0.0 {
            self.missed += 1;
            self.max_lateness = self.max_lateness.max(lateness);
        } else {
            self.met += 1;
        }
        self
    }
}

/// Time-sensitive steps (ENGINE_PLAN 1.4): `steps` services of a step that declares `max_wait`,
/// `late` of them started more than `max_wait` after the step became ready (its last
/// dependency's finish), and the worst such lateness beyond `max_wait`, in minutes. A Single
/// step counts once per plate, a Multi step once per group. All zero when no step declares one.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub struct TimeSensitive {
    pub steps: usize,
    pub late: usize,
    pub worst_lateness: f64,
}

impl TimeSensitive {
    /// One service of a time-sensitive step that started `waited` minutes after it was ready.
    pub fn record(&mut self, waited: f64, max_wait: f64) {
        self.steps += 1;
        if waited > max_wait {
            self.late += 1;
            self.worst_lateness = self.worst_lateness.max(waited - max_wait);
        }
    }
}

impl Results {
    /// Compute system efficiency as geometric mean of execution and facility efficiency.
    /// S = √(E × U)
    /// This balances both dimensions and penalizes imbalance.
    pub fn compute_system_efficiency(exec_eff: f64, fac_util: f64) -> f64 {
        (exec_eff * fac_util).sqrt()
    }

    /// Mean reroute latency (S-73): the interval from a failure being reported to the
    /// alternate device actually starting the work, over every reroute this run
    /// answered. `None` when nothing rerouted.
    ///
    /// NOT ~0 for a `local` run, deliberately: one process still charges the dot its
    /// travel to the alternate bench and whatever it queues there. That structural
    /// part is exactly what cancels in S-74's cloud-minus-local difference, leaving
    /// the transport's own discovery cost.
    pub fn avg_reroute_latency(&self) -> Option<f64> {
        let answered: Vec<f64> = self.failures.iter().filter_map(|f| f.latency).collect();
        let n = answered.len();
        (n > 0).then(|| answered.iter().sum::<f64>() / n as f64)
    }
}

/// Visits recorded across a set of outcomes: one per stamp a dot carries — the numerator
/// `avg_complexity` averages and the denominator the fleet's share is read against
/// (S-126). One spelling of the sum, so "how many visits" cannot come to mean two
/// different numbers in two reports. Free rather than a `Results` method because
/// `compute_avg_complexity` needs it before a `Results` exists.
#[cfg(feature = "cloud")]
pub fn visits(experiments: &[Outcome]) -> usize {
    experiments
        .iter()
        .flat_map(|e| e.path.dots.iter())
        .map(|dot| dot.arrivals.len())
        .sum()
}

/// The plan's own visits: `visits` without the Q3 parks, which are overhead (rebuild slice 12).
pub fn plan_visits(experiments: &[Outcome]) -> usize {
    let dots = experiments.iter().flat_map(|e| e.path.dots.iter());
    dots.map(|dot| dot.parks.iter().filter(|&&park| !park).count()).sum()
}

/// Per-experiment outcome produced by the engine.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Outcome {
    pub path: paths::ExperimentPath,
    pub requested: f64,
    pub arrival: f64,
    pub finish: f64,
    pub backlog_time: f64,
    /// The experiment's priority label, `None` when it has none (`DemandEvent::priority`).
    pub priority: Option<u8>,
    /// Which entry of the experiment file it came from (`DemandEvent::entry`), if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<usize>,
    /// The copy of its workcell (`[[zone]] copies`) it was placed in at admission, from 1; `None`
    /// when its zone is built once or it has none (`core/cells`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copy: Option<u16>,
}

impl Outcome {
    /// Minutes a plate of it stood waiting for an instrument, on average over its plates.
    pub fn idle_per_plate(&self) -> f64 {
        self.path.total_idle_time / self.path.dots.len().max(1) as f64
    }

    /// Submission to result: the wait for storage room and everything after it.
    pub fn time_to_result(&self) -> f64 {
        self.finish - self.requested
    }
}

pub(super) struct VisitCounts {
    pub staging: f64,
    pub liquid: f64,
    pub incubate: f64,
    pub measurement: f64,
    pub total: f64,
}
