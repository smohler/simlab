//! Planned days on the command line (issue #83).
//!
//! The planner and the repair are in the rule's name, as `--scheduler` takes it:
//! `planned:<planner>` follows the day's plan with right-shift repair, `replanned:<planner>` plans
//! the rest of the day again at each failure, `reinserted:<planner>` moves only the failed
//! instrument's work, each entry where inserting it costs least (insertion repair),
//! `planned-nd:<planner>` and `reinserted-nd:<planner>` follow those two non-delay (no instrument
//! idles while a plate waits in its queue), and `<planner>` is any rule (its failure-free run,
//! recorded) or `cpsat` (CP-SAT, in a build with the `cpsat` feature; a plain build refuses it by
//! name). How CP-SAT plans is set here: `--plan-objective` and `--plan-budget`, over the params
//! file's `plan_objective` and `plan_budget`. A day's plan can be saved (`--save-plan`) and a
//! saved one followed, many times (`--follow-plan`): `files.rs`. The plan's own figures are
//! printed beside what happened: `print.rs`.

mod files;
mod print;

pub use files::{rule, Day};
pub use print::print;

use super::args::Cli;
use simlab::parameters::Parameters;
use std::path::PathBuf;

#[derive(clap::Args, Debug)]
pub struct PlanArgs {
    /// What CP-SAT plans for (planned:cpsat, replanned:cpsat): time-to-result (the total of every
    /// experiment's time to result) or makespan (when the day's last result is in), over the
    /// params file's plan_objective. A rule's simulation has no objective and does not read it
    #[arg(long, value_name = "GOAL", value_parser = ["time-to-result", "makespan"])]
    pub plan_objective: Option<String>,

    /// How long CP-SAT searches each time it plans, in its deterministic time (OR-tools calibrates
    /// a unit to about a second of one worker; one budget gives one plan), over the params file's
    /// plan_budget (default 5)
    #[arg(long, value_name = "UNITS")]
    pub plan_budget: Option<f64>,

    /// Write the day's plan as JSON before the run follows it. Needs --scheduler
    /// planned:<planner>, replanned:<planner>, reinserted:<planner>, planned-nd:<planner> or
    /// reinserted-nd:<planner>
    #[arg(long, value_name = "FILE", conflicts_with = "follow_plan")]
    pub save_plan: Option<PathBuf>,

    /// Follow the plan saved in this file (--save-plan) instead of planning the day: with
    /// right-shift repair, or planned again at each failure under --scheduler
    /// replanned:<planner>, or repaired by insertion under --scheduler reinserted:<planner>;
    /// non-delay under planned-nd:<planner> or reinserted-nd:<planner>. Refused unless it is a plan of this run's day (its lab, work and seed)
    #[arg(long, value_name = "FILE")]
    pub follow_plan: Option<PathBuf>,
}

/// `--plan-objective` and `--plan-budget` onto the parameters, then the planner's settings
/// checked, whichever set them.
pub fn apply(p: &mut Parameters, cli: &Cli) {
    if let Some(goal) = &cli.plan.plan_objective {
        p.plan_objective = goal.replace('-', "_");
    }
    if let Some(units) = cli.plan.plan_budget {
        p.plan_budget = units;
    }
    if let Err(e) = p.check_plan() {
        fail(&e);
    }
}

/// A plan is saved or followed by ONE local run: every other mode runs other days, or none here.
pub fn refuse_other_modes(cli: &Cli) {
    let flag = match (&cli.plan.save_plan, &cli.plan.follow_plan) {
        (Some(_), _) => "--save-plan",
        (_, Some(_)) => "--follow-plan",
        _ => return,
    };
    let other = crate::dispatch::is_multi_run_mode(cli) || cli.seeds > 1 || cli.deploy.is_some() || cli.detach;
    if other || cli.fidelity != simlab::fidelity::Fidelity::Local {
        fail(&format!("{flag} goes with a single local run; it cannot be combined with --seeds, --fidelity cloud, --deploy, --detach or an analysis"));
    }
}

fn fail(why: &str) -> ! {
    eprintln!("Error: {why}");
    std::process::exit(1);
}
