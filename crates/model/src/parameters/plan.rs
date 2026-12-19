//! The planner's settings (issue #83, `Parameters::plan_objective`, `Parameters::plan_budget`):
//! read only by the CP-SAT planner, checked on every run so a typo is refused by name rather
//! than planned for the default.

use super::Parameters;

/// What `plan_objective` may say.
pub const PLAN_OBJECTIVES: [&str; 2] = ["time_to_result", "makespan"];

impl Parameters {
    pub fn check_plan(&self) -> Result<(), String> {
        if !PLAN_OBJECTIVES.contains(&self.plan_objective.as_str()) {
            return Err(format!("plan_objective = \"{}\" is not one of {}", self.plan_objective, PLAN_OBJECTIVES.join(", ")));
        }
        if !(self.plan_budget.is_finite() && self.plan_budget > 0.0) {
            return Err(format!("plan_budget = {} is not a positive number of CP-SAT's time units", self.plan_budget));
        }
        Ok(())
    }

    /// Does the CP-SAT planner minimise the makespan (else the total time to result)?
    pub fn plans_makespan(&self) -> bool {
        self.plan_objective == "makespan"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_objective_or_a_budget_of_nothing_is_refused_by_name() {
        assert!(Parameters::default().check_plan().is_ok());
        let goal = |o: &str| Parameters { plan_objective: o.to_string(), ..Parameters::default() };
        assert!(goal("makespan").check_plan().is_ok() && goal("makespan").plans_makespan());
        assert!(goal("fastest").check_plan().unwrap_err().contains("plan_objective = \"fastest\""));
        for b in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let p = Parameters { plan_budget: b, ..Parameters::default() };
            assert!(p.check_plan().unwrap_err().contains("plan_budget"), "{b}");
        }
    }
}
