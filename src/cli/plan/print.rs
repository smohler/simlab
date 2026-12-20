//! A planned day's plan beside what happened (`Results::plan`): the plan's mean time to result
//! and makespan, the run's own, and how many times the day was planned again. Figures only; the
//! person reads the gap.

use simlab::engine::Results;

/// The plan's lines, when the rule followed one; nothing otherwise.
pub fn print(r: &Results) {
    lines(r).iter().for_each(|l| println!("{l}"));
}

/// What [`print`] prints.
pub fn lines(r: &Results) -> Vec<String> {
    let Some(p) = &r.plan else { return Vec::new() };
    let happened = r.makespan.map_or("no makespan (the work was not one batch: --day-batch)".to_string(), |m| format!("{m:.1} min happened"));
    vec![
        format!("Day plan:        planned by {}, at the start of the day", p.planner),
        format!("  To result:     {}, {:.1} min happened (mean)", planned(p.result_time), r.avg_result_time),
        format!("  Makespan:      {}, {happened}", planned(p.makespan)),
        revisions(p),
    ]
}

/// How many times the plan was revised at a failure, named for how.
fn revisions(p: &simlab::engine::DayPlan) -> String {
    match p.repair.as_str() {
        "insertion" => format!("  Repairs:       {}, by insertion", p.replans),
        _ => format!("  Re-plans:      {}", p.replans),
    }
}

fn planned(minutes: Option<f64>) -> String {
    minutes.map_or("no planned time (the plan names no starts)".to_string(), |m| format!("{m:.1} min planned"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use simlab::engine::DayPlan;

    fn results(plan: Option<DayPlan>, makespan: Option<f64>) -> Results {
        let p = simlab::parameters::Parameters { total_experiments: 3, ..Default::default() };
        let g = simlab::graph::Graph::build(&p);
        let mut r = simlab::engine::run(&g, &p, &simlab::demand::generate(&p, 1), 1, &*simlab::scheduler::from_name("fcfs"));
        (r.plan, r.makespan, r.avg_result_time) = (plan, makespan, 120.0);
        r
    }

    #[test]
    fn a_rule_that_decides_as_it_goes_prints_no_plan() {
        assert!(lines(&results(None, None)).is_empty());
    }

    #[test]
    fn the_plan_is_printed_beside_what_happened() {
        let plan = DayPlan { planner: "cpsat".into(), result_time: Some(100.0), makespan: Some(300.0), replans: 2, repair: "re-plan".into() };
        let text = lines(&results(Some(plan.clone()), Some(320.0))).join("\n");
        for said in ["planned by cpsat", "100.0 min planned, 120.0 min happened (mean)", "300.0 min planned, 320.0 min happened", "Re-plans:      2"] {
            assert!(text.contains(said), "{said}: {text}");
        }
        let inserted = lines(&results(Some(DayPlan { repair: "insertion".into(), ..plan }), Some(320.0))).join("\n");
        assert!(inserted.contains("Repairs:       2, by insertion") && !inserted.contains("Re-plans"), "{inserted}");
    }

    #[test]
    fn a_plan_without_times_or_a_run_without_a_batch_says_so() {
        let plan = DayPlan { planner: "srtf".into(), ..DayPlan::default() };
        let text = lines(&results(Some(plan), None)).join("\n");
        assert!(text.contains("no planned time") && text.contains("not one batch"), "{text}");
    }
}
