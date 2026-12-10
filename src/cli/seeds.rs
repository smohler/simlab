//! `--seeds N` (issue #33): the run, or each rule of `--compare schedulers`, on N seeds from
//! `--seed` up, each figure printed as its mean and range (`simlab::spread`). One seed is one
//! draw: the same lab and load can miss 1% of a step on one seed and 9% on another, and a
//! decision that rests on the first never sees the second.

use super::args::Cli;
use simlab::parameters::Parameters;
use simlab::spread::{self, Figure};
use simlab::{engine, scheduler};

/// The rule in `params` on every seed. False when `--seeds` asks for one, which is a plain run.
pub fn run(params: &Parameters, cli: &Cli) -> bool {
    if cli.seeds <= 1 {
        return false;
    }
    let runs = runs(params, cli);
    println!("\n--- {} on {} seeds ({}..{}) ---", params.scheduler_type, cli.seeds, cli.seed, cli.seed + cli.seeds - 1);
    print(&spread::figures(&runs));
    true
}

/// Each rule of a comparison on every seed: its figures side by side.
pub fn compare(params: &Parameters, cli: &Cli, rules: &[String]) {
    for name in rules {
        let selected = Parameters { scheduler_type: name.clone(), ..params.clone() };
        println!("\n--- {name} on {} seeds ---", cli.seeds);
        print(&spread::figures(&runs(&selected, cli)));
    }
}

/// `params`' rule on each seed, the scenario redrawn on that seed.
fn runs(params: &Parameters, cli: &Cli) -> Vec<engine::Results> {
    let rule = scheduler::from_name(&params.scheduler_type);
    (cli.seed..cli.seed + cli.seeds)
        .map(|seed| {
            let (g, events) = crate::simulate::build_scenario_at(params, cli, seed);
            engine::run(&g, params, &events, seed, &*rule)
        })
        .collect()
}

fn print(figures: &[Figure]) {
    let w = figures.iter().map(|f| f.name.chars().count()).max().unwrap_or(0);
    println!("  {:w$} {:>10} {:>10} {:>10}", "", "mean", "least", "most");
    for f in figures {
        println!("  {:w$} {:>10.2} {:>10.2} {:>10.2}", f.name, f.mean, f.min, f.max);
    }
}
