//! Parameter loading and CLI overrides. Split out of `main.rs` (C7): that file
//! was 422 LOC against the 250 limit. Pure move — template writing, JSON loading,
//! the optional `--samples/--steps/--node-ratios` overrides and ratio validation
//! are unchanged, only relocated.

use super::*;

pub(crate) fn write_template() {
    let path = template_path();
    let json = parameters::Parameters::default().to_template_with_examples();
    match std::fs::write(&path, &json) {
        Ok(()) => println!("Template written to {}", path.display()),
        Err(e) => eprintln!("Error: {e}"),
    }
}

pub(crate) fn load_params(cli: &Cli) -> parameters::Parameters {
    let mut p = load_base_params(&cli.params);
    if let Some(bal) = cli.dist_balance {
        p.dist_balance = bal;
    }
    apply_optional_params(&mut p, cli);
    p
}

/// A GENERATED week must give the rule of a SINGLE run something to order (rms needs a
/// recurring stream). Called where one run starts (`prepare_run`, `dispatch_fidelity`,
/// `dispatch_detach`), never from `load_params`: bench, compare and deploy run for every rule
/// or none. An experiments FILE is exempt: `inputs::check` judges its labels.
pub(crate) fn refuse_unorderable_week(p: &parameters::Parameters, cli: &Cli) {
    if cli.experiments.is_some() {
        return;
    }
    if let Err(e) = scheduler::inputs::check_week(&p.scheduler_type, p) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

/// The single-rule analyses (`--sweep`, `--curves`, `--sensitivity`, `--montecarlo`) run ONE rule
/// over many weeks: refuse a week it cannot order (rms with no recurring
/// task) by name, and say once what the rule was given that the person did not provide, as a
/// single run's summary does. (Rebuild slice 12.)
pub(crate) fn declare_analysis_inputs(p: &parameters::Parameters, cli: &Cli) {
    refuse_unorderable_week(p, cli);
    if cli.experiments.is_none() {
        crate::cli::classes::require(p);
    }
    let rule = scheduler::from_name(&p.scheduler_type);
    let events = demand::generate(p, cli.seed);
    let supplied = scheduler::inputs::report_for(rule.name(), rule.needs(), p, &events);
    if !supplied.is_empty() {
        eprintln!("Inputs supplied, for every run of this analysis:");
    }
    scheduler::inputs::announce(&supplied);
}

fn load_base_params(path: &Option<std::path::PathBuf>) -> parameters::Parameters {
    match path {
        Some(p) => parameters::Parameters::from_file(p).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(1);
        }),
        None => parameters::Parameters::default(),
    }
}

fn apply_optional_params(p: &mut parameters::Parameters, cli: &Cli) {
    apply_sample_params(p, cli);
    apply_step_params(p, cli);
    apply_node_ratios_param(p, cli);
    apply_class_mix_param(p, cli);
    apply_facility_size_param(p, cli);
    apply_scheduler_param(p, cli);
    apply_lab_param(p, cli);
    apply_day_batch_param(p, cli);
    crate::cli::plan::apply(p, cli);
}

/// `--day-batch [MINUTE]`: the generated work as one batch (`Parameters::day_batch`); with no
/// minute, the params file's own, or the lab's first opening. Last, after `--lab` sets the hours.
fn apply_day_batch_param(p: &mut parameters::Parameters, cli: &Cli) {
    if let Some(minute) = cli.day_batch {
        p.day_batch = Some(minute.or(p.day_batch).unwrap_or_else(|| p.first_opening()));
    }
    if p.day_batch.is_some() && cli.experiments.is_some() {
        eprintln!("Warning: day_batch is ignored: --experiments states when each experiment is submitted");
    }
    if let Err(e) = p.check_day_batch() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

/// `--lab`: the manifest's transit and scale, onto the parameters every consumer reads.
/// Last, so a declared lab overrides the params file's facility fields.
///
/// The file is read here AND again by `simulate::build_scenario`, which builds the graph:
/// threading a parsed manifest through `dispatch_command`'s every path would touch a
/// dozen signatures to save re-reading a few kilobytes. Reading it here first also means
/// a malformed manifest is refused before any work starts.
fn apply_lab_param(p: &mut parameters::Parameters, cli: &Cli) {
    let Some(ref path) = cli.lab else { return };
    let manifest = graph::lab::load(path).unwrap_or_else(|e| {
        eprintln!("Error: {e}");
        std::process::exit(1);
    });
    graph::lab::apply(p, &manifest);
}

/// `--scheduler` overrides `scheduler_type`, and the rule is validated HERE, whichever set it,
/// rather than at construction: `from_name` falls back to fcfs silently, so a typo (or
/// `planned:cpsat` in a build without CP-SAT, from a params file) would otherwise run the wrong
/// algorithm under the requested label.
fn apply_scheduler_param(p: &mut parameters::Parameters, cli: &Cli) {
    if let Some(ref name) = cli.scheduler {
        p.scheduler_type = name.clone();
    }
    if let Err(e) = scheduler::try_from_name(&p.scheduler_type) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

/// `--facility-size` lands here, alongside every other CLI override, so plain
/// runs honour it too and not just the bench path.
fn apply_facility_size_param(p: &mut parameters::Parameters, cli: &Cli) {
    let Some(ref name) = cli.facility_size else { return };
    let size: parameters::FacilitySize = name.parse().unwrap_or_else(|e: String| {
        eprintln!("Error: {e}");
        std::process::exit(1);
    });
    p.bpa_num = size.bpa_num();
    p.ipb_num = size.ipb_num();
    p.storage_capacity = size.storage_capacity();
}

fn apply_sample_params(p: &mut parameters::Parameters, cli: &Cli) {
    if let Some(min) = cli.samples_min {
        p.samples_min = min;
    }
    if let Some(max) = cli.samples_max {
        p.samples_max = max;
    }
}

fn apply_step_params(p: &mut parameters::Parameters, cli: &Cli) {
    if let Some(min) = cli.steps_min {
        p.steps_min = min;
    }
    if let Some(max) = cli.steps_max {
        p.steps_max = max;
    }
}

fn apply_node_ratios_param(p: &mut parameters::Parameters, cli: &Cli) {
    if let Some(ref ratios) = cli.node_ratios {
        if !(5..=6).contains(&ratios.len()) {
            eprintln!("Error: --node-ratios requires 5 or 6 values (Storage, Single/Long, Multi/Short, Multi/Long, Trash[, Single/Short])");
            std::process::exit(1);
        }
        p.node_type_ratios = [ratios[0], ratios[1], ratios[2], ratios[3], ratios[4], ratios.get(5).copied().unwrap_or(0.0)];
        if let Err(e) = validate_ratios(&p.node_type_ratios) {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    }
}

/// `--class-mix a,b,c[,d]`: the weights of Single/Long, Multi/Short, Multi/Long and (the fourth,
/// 0 when left out) Single/Short, validated as
/// `Parameters::validate` validates the field. A file workload carries its own classes, so
/// the flag is said to be inert there rather than looking applied.
fn apply_class_mix_param(p: &mut parameters::Parameters, cli: &Cli) {
    let Some(ref mix) = cli.class_mix else { return };
    if !(3..=4).contains(&mix.len()) {
        eprintln!("Error: --class-mix requires 3 or 4 values (Single/Long, Multi/Short, Multi/Long[, Single/Short])");
        std::process::exit(1);
    }
    p.class_mix = [mix[0], mix[1], mix[2], mix.get(3).copied().unwrap_or(0.0)];
    if let Err(e) = p.validate() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
    if cli.experiments.is_some() {
        eprintln!("Warning: --class-mix is ignored: --experiments supplies each experiment's classes");
    }
}

pub(crate) fn validate_ratios(ratios: &[f64; 6]) -> Result<(), String> {
    for (i, &r) in ratios.iter().enumerate() {
        if !(0.0..=1.0).contains(&r) {
            return Err(format!("node_ratios[{}] = {:.3} is out of range [0.0, 1.0]", i, r));
        }
    }
    let sum: f64 = ratios.iter().sum();
    if (sum - 1.0).abs() > 0.001 {
        return Err(format!("node_ratios must sum to 1.0, but sum is {:.6}", sum));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratios_summing_to_one_are_accepted() {
        assert!(validate_ratios(&[0.2, 0.2, 0.2, 0.2, 0.2, 0.0]).is_ok());
    }

    #[test]
    fn ratios_not_summing_to_one_are_rejected() {
        let err = validate_ratios(&[0.5, 0.2, 0.2, 0.2, 0.2, 0.0]).unwrap_err();
        assert!(err.contains("must sum to 1.0"), "{err}");
    }

    #[test]
    fn out_of_range_ratio_is_rejected() {
        let err = validate_ratios(&[-0.1, 0.3, 0.3, 0.3, 0.2, 0.0]).unwrap_err();
        assert!(err.contains("out of range"), "{err}");
    }

    #[test]
    fn cli_overrides_reach_the_parameters() {
        let cli = Cli::parse_from(vec!["simlab", "--samples-min", "7", "--steps-max", "9"]);
        let p = load_params(&cli);
        assert_eq!(p.samples_min, 7);
        assert_eq!(p.steps_max, 9);
    }

    #[test]
    fn defaults_survive_an_empty_command_line() {
        let cli = Cli::parse_from(vec!["simlab"]);
        let p = load_params(&cli);
        assert!(cli.dist_balance.is_none());
        assert_eq!(p.dist_balance, parameters::Parameters::default().dist_balance);
    }

    #[test]
    fn dist_balance_flag_overrides_when_given() {
        let cli = Cli::parse_from(vec!["simlab", "-d", "0.75"]);
        assert_eq!(load_params(&cli).dist_balance, 0.75);
    }

    #[test]
    fn scheduler_flag_overrides_the_params_file_value() {
        let cli = Cli::parse_from(vec!["simlab", "--scheduler", "edf"]);
        assert_eq!(load_params(&cli).scheduler_type, "edf");
    }

    /// The rejection itself exits the process, so it is asserted at the CLI level
    /// in `tests/protocol.rs`; here only that omitting the flag changes nothing.
    #[test]
    fn omitting_the_scheduler_flag_leaves_the_default_alone() {
        let cli = Cli::parse_from(vec!["simlab"]);
        let expected = parameters::Parameters::default().scheduler_type;
        assert_eq!(load_params(&cli).scheduler_type, expected);
    }
}
