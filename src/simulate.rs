//! Scenario construction and the run/compare drivers. Split out of `main.rs`
//! (C7): that file was 422 LOC against the 250 limit. Pure move — the scenario
//! builder, the single-run driver and the scheduler comparison driver are
//! unchanged, only relocated.

use super::*;

pub(crate) fn run_comparison(params: &parameters::Parameters, cli: &Cli) {
    let sched_list = &cli.compare[1];
    let sched_names: Vec<String> = sched_list.split(',').map(|s| s.trim().to_string()).collect();
    refuse_unknown(&sched_names);
    if cli.seeds > 1 {
        return cli::seeds::compare(params, cli, &sched_names);
    }
    let (rows, cells) = comparison_rows(params, cli, &sched_names);
    let fmt = get_format(cli);
    format::print_comparison(&rows, &fmt);
    if matches!(fmt, format::Format::Table) {
        cli::compare::print_cells_note(&cells);
        // Each rule's run switched on what IT ranks on. JSON rows carry `inputs` as a field; CSV
        // keeps its four fixed columns, so a CSV comparison does not say it.
        rows.iter().for_each(|(name, r)| cli::output::print_inputs(r, &format!("Inputs supplied ({name}):")));
    }
}

/// Each rule's run on the scenario built for it.
/// Each rule's run, and the lab's one-batch cells (`Graph::one_batch_cells`).
fn comparison_rows(params: &parameters::Parameters, cli: &Cli, sched_names: &[String]) -> (Vec<(String, engine::Results)>, Vec<String>) {
    let (mut rows, mut cells) = (Vec::new(), Vec::new());
    for name in sched_names {
        // S-151: the scenario is built per scheduler, with that scheduler SELECTED, so each
        // reads the stream it ranks on. Arrivals and complexity are salt-independent of the
        // stream settings, so the schedulers still face one facility load.
        let selected = parameters::Parameters { scheduler_type: name.clone(), ..params.clone() };
        let (g, events) = build_scenario(&selected, cli);
        if rows.is_empty() && cli.output.is_none() {
            print_lab_banner(&g); // once, and never into a JSON/CSV stream
        }
        cells = g.one_batch_cells();
        let s = scheduler::from_name(name);
        rows.push((name.clone(), engine::run(&g, &selected, &events, cli.seed, &*s)));
    }
    (rows, cells)
}

/// Every name is checked before any rule runs, as `--scheduler` is: `from_name` falls back
/// to fcfs silently, so a typo used to print fcfs's numbers under the typo's label.
fn refuse_unknown(names: &[String]) {
    if let Some(e) = names.iter().find_map(|n| scheduler::try_from_name(n).err()) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn get_format(cli: &Cli) -> format::Format {
    cli.output.as_ref().map(|s| format::Format::from_str(s)).unwrap_or(format::Format::Table)
}

pub(crate) fn run_simulation(params: &parameters::Parameters, cli: &Cli) {
    #[cfg(feature = "profiling")]
    let mut phases = simlab::profiling::SectionTimer::new();

    #[cfg(feature = "profiling")]
    phases.start("scenario build (demand + graph)");
    let (g, events, scheduler) = prepare_run(params, cli);
    #[cfg(feature = "profiling")]
    phases.start("engine run");
    let results = engine::run(&g, params, &events, cli.seed, &*scheduler);
    #[cfg(feature = "profiling")]
    phases.start("output");
    print_run_output(&results, cli);
    write_schedule(&results, &g, cli);
    #[cfg(feature = "profiling")]
    report_profiles(&mut phases);
}

/// Graph + demand + scheduler, so `run_simulation` stays inside the 16-line
/// limit once the phase spans are interleaved with it.
fn prepare_run(
    params: &parameters::Parameters,
    cli: &Cli,
) -> (graph::Graph, Vec<demand::DemandEvent>, Box<dyn scheduler::Scheduler>) {
    crate::params::refuse_unorderable_week(params, cli);
    let (g, events) = build_scenario(params, cli);
    print_lab_banner(&g);
    if cli.verbose {
        print_graph_summary(&g, params, cli.show_traits);
    }
    let day = cli::plan::Day { params, graph: &g, events: &events, seed: cli.seed };
    let scheduler = cli::plan::rule(&day, cli).unwrap_or_else(|| scheduler::from_name(&params.scheduler_type));
    (g, events, scheduler)
}

/// `--schedule` writes the per-step timetable BESIDE the metrics rather than
/// instead of them: a submitted protocol needs both "how did the facility do" and
/// "what exactly would it run". No flag, no file, no cost.
fn write_schedule(results: &engine::Results, g: &graph::Graph, cli: &Cli) {
    let Some(ref path) = cli.schedule else { return };
    match simlab::report::schedule::write(path, results, g) {
        Ok(n) => println!("Schedule: {n} visits written to {}", path.display()),
        Err(e) => eprintln!("Error: {e}"),
    }
}

fn print_run_output(results: &engine::Results, cli: &Cli) {
    if cli.verbose {
        print_experiments(results);
    }
    print_results(results);
}

/// Phase totals first, then the per-call atomic counter reports. The walk's two (`paths`'
/// builder and helpers) went with the walk in rebuild slice 5b.
///
/// `print_scheduler_profile` was dropped here (task 6): all three of its counters
/// had a reader and zero bump sites, so it printed `Calls: 0` unconditionally.
/// `just test::prof` covers those functions by sampling instead.
#[cfg(feature = "profiling")]
fn report_profiles(phases: &mut simlab::profiling::SectionTimer) {
    phases.stop();
    eprintln!("\n{}", phases.report());
    engine::print_engine_profile();
    graph::print_graph_profile();
}

/// Graph + demand. With `--experiments` the SUBMITTED graphs are the demand:
/// `total_experiments` and the random complexity draws are ignored entirely, and
/// arrival times come from the file (`submit_time`, default 0.0).
pub(crate) fn build_scenario(
    params: &parameters::Parameters,
    cli: &Cli,
) -> (graph::Graph, Vec<demand::DemandEvent>) {
    build_scenario_at(params, cli, cli.seed)
}

/// [`build_scenario`] on `seed` rather than `--seed` (`--seeds`, `cli/seeds.rs`).
pub(crate) fn build_scenario_at(
    params: &parameters::Parameters,
    cli: &Cli,
    seed: u64,
) -> (graph::Graph, Vec<demand::DemandEvent>) {
    if let Some(ref path) = cli.experiments {
        let g = facility(params, cli);
        let ev = load_experiments(path, params, &g, seed);
        return (g, ev);
    }
    if cli.simple {
        let g = graph::Graph::simple(params);
        let ev = single_event(params, seed);
        return (g, vec![ev]);
    }
    let g = facility(params, cli);
    if let Err(e) = simlab::labweek::check_classes(params, &g) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
    let ev = demand::generate(params, seed);
    (g, ev)
}

/// `--simple`'s one experiment, at time zero, with the parameters' fixed workload, its plan
/// drawn as `demand::generate` draws one.
fn single_event(params: &parameters::Parameters, seed: u64) -> demand::DemandEvent {
    let mut ev = vec![demand::DemandEvent {
        time: 0.0,
        experiment_id: 0,
        samples: params.samples,
        steps: params.steps,
        ..demand::DemandEvent::default()
    }];
    simlab::paths::plan::draw::assign_plans(&mut ev, params, seed);
    ev.remove(0)
}

/// The statistical facility, or the declared one when `--lab` names a manifest.
fn facility(params: &parameters::Parameters, cli: &Cli) -> graph::Graph {
    let Some(ref path) = cli.lab else { return graph::Graph::build(params) };
    graph::Graph::from_lab_file(path, params).unwrap_or_else(|e| {
        eprintln!("Error: {e}");
        std::process::exit(1);
    })
}

/// Read against the facility already built, so a step on a class the lab lacks is refused by
/// name (`protocol::events_for`) rather than reaching the scheduler, where it panicked.
fn load_experiments(
    path: &std::path::Path,
    params: &parameters::Parameters,
    g: &graph::Graph,
    seed: u64,
) -> Vec<demand::DemandEvent> {
    simlab::protocol::load(path, params, g, seed).unwrap_or_else(|e| {
        eprintln!("Error: {e}");
        std::process::exit(1);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_simple_sim() {
        let p = parameters::Parameters::default();
        let cli = Cli::parse_from(vec!["simlab", "--simple"]);
        let (g, ev) = build_scenario(&p, &cli);
        assert!(g.nodes.len() >= 4);
        assert_eq!(ev.len(), 1);
    }

    #[test]
    fn full_scenario_builds_a_graph_and_many_events() {
        let p = parameters::Parameters::default();
        let cli = Cli::parse_from(vec!["simlab"]);
        let (g, ev) = build_scenario(&p, &cli);
        assert!(g.nodes.len() > 4);
        assert_eq!(ev.len(), p.total_experiments);
    }

    #[test]
    fn default_output_format_is_table() {
        let cli = Cli::parse_from(vec!["simlab"]);
        assert!(matches!(get_format(&cli), format::Format::Table));
    }
}
