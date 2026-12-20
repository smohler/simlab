//! A planned day's own figures, set beside what happened (issue #83, `Results::plan`): what the
//! plan made at the start of the day said the day would take, and how often it was planned
//! again. Figures only: nothing here says whether the day kept to its plan well enough.

use serde::Serialize;

/// The day's plan, as the rule that followed it reports it (`Session::day_plan`).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DayPlan {
    /// What planned it: the rule whose failure-free run was recorded, or `cpsat`.
    pub planner: String,
    /// The plan's mean minutes from submission to each experiment's last planned end, over the
    /// experiments submitted from the warm-up on (as `avg_result_time` counts them; a derived
    /// experiment, whose submission no plan knows, is left out). `None` when the plan names no
    /// starts, or is not of this day.
    pub result_time: Option<f64>,
    /// The plan's minutes from the first submission to its last planned end; `None` as above.
    pub makespan: Option<f64>,
    /// How many times the plan was revised at a failure: the rest of the day planned again
    /// (`replanned:<planner>`), or the failed instruments' work inserted again (`reinserted:<planner>`).
    pub replans: usize,
    /// How a failure is met while the plan is followed: `right-shift`, `re-plan` or `insertion`.
    pub repair: String,
}
