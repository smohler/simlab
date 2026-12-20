//! A planned day's own figures (`Results::plan`, issue #83): what the plan the day started from
//! said it would take, set beside what happened, and how often the day was planned again.
//!
//! The day is `timetable.rs`'s: the default generated lab, 150 experiments at minute 0.

use super::timetable::day;
use simlab::engine::{self, Results};
use simlab::scheduler::{self, Following, Planned, Replanned, Scheduler};

fn run(rule: &dyn Scheduler, name: &str, seed: u64, failures: (f64, f64)) -> Results {
    let (g, mut p, ev) = day(name, seed);
    (p.fail_rate, p.downtime) = failures;
    engine::run(&g, &p, &ev, seed, rule)
}

/// With no failure a rule's own plan IS its day (`planned.rs`), so the plan's figures are what
/// happened: the mean time to result and the makespan, to the float, for every rule.
#[test]
fn with_no_failures_the_plan_says_what_happens() {
    for name in scheduler::names() {
        let r = run(&Planned::new(scheduler::from_name(name)), name, 21, (0.0, 0.0));
        let plan = r.plan.clone().unwrap_or_else(|| panic!("{name}: a planned day reports its plan"));
        assert_eq!((plan.planner.as_str(), plan.replans), (name, 0), "{name}");
        let (planned, happened) = (plan.result_time.expect("timed"), r.avg_result_time);
        assert!((planned - happened).abs() < 1e-6, "{name}: planned {planned}, happened {happened}");
        let (planned, happened) = (plan.makespan.expect("timed"), r.makespan.expect("a day batch"));
        assert!((planned - happened).abs() < 1e-6, "{name}: planned makespan {planned}, happened {happened}");
    }
}

/// Under failures the plan's figures stay the plan's (those of its failure-free day), and a day
/// planned again counts each re-plan it made.
#[test]
fn under_failures_the_plan_is_kept_and_each_replan_counted() {
    let calm = run(&Planned::new(scheduler::from_name("srtf")), "srtf", 2, (0.0, 0.0)).plan.expect("a plan");
    let shifted = run(&Planned::new(scheduler::from_name("srtf")), "srtf", 2, (0.2, 240.0));
    assert_eq!(shifted.plan.as_ref(), Some(&calm), "right-shift keeps the day's plan and never re-plans");
    let replanned = Replanned::new(scheduler::from_name("srtf"));
    let r = run(&replanned, "srtf", 2, (0.2, 240.0));
    let plan = r.plan.expect("a plan");
    assert!(plan.replans > 0, "precondition: it re-planned");
    assert_eq!(plan.replans, replanned.revisions().len());
    assert_eq!((plan.result_time, plan.makespan), (calm.result_time, calm.makespan), "the figures are of the day's first plan");
}

/// A rule that decides as it goes has no plan to report; a saved plan followed reports its own.
#[test]
fn only_a_rule_that_follows_a_plan_reports_one() {
    assert!(run(&*scheduler::from_name("srtf"), "srtf", 3, (0.05, 120.0)).plan.is_none());
    let (g, p, ev) = day("heft", 3);
    let saved = scheduler::plan_day(&g, &p, &ev, 3, &*scheduler::from_name("heft"));
    let plan = run(&Following::new(saved), "heft", 3, (0.05, 120.0)).plan.expect("a plan");
    assert_eq!(plan.planner, "heft");
}

/// A name's form: `planned:`, `replanned:` or `reinserted:`, a rule or `cpsat`; a build without
/// CP-SAT says so.
#[test]
fn a_planned_name_is_a_planner_and_a_repair() {
    use scheduler::Repair;
    let form = |n: &str| scheduler::Form::of(n).expect("a form").expect("resolves");
    let repairs = ["planned:srtf", "replanned:srtf", "reinserted:srtf"].map(|n| form(n).repair);
    assert_eq!(repairs, [Repair::Shift, Repair::Replan, Repair::Insert]);
    assert_eq!(form("replanned:edf").planner.name(), "edf");
    assert!(scheduler::Form::of("srtf").is_none());
    let cpsat = scheduler::Form::of("planned:cpsat").expect("a form");
    match cfg!(feature = "cpsat") {
        true => assert_eq!(cpsat.expect("built with CP-SAT").planner.name(), "cpsat"),
        false => assert!(cpsat.err().expect("refused").contains("this build has no CP-SAT planner")),
    }
}
