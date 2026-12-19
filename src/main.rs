use clap::Parser;

mod cli;
mod dispatch;
mod fleet;
mod params;
mod simulate;

use cli::args::{Cli, template_path};
use cli::benchmark;
use cli::compare;
use cli::format;
use cli::output::{print_experiments, print_graph_summary, print_lab_banner, print_results};
use cli::paramsweep;
use cli::sensitivity;
use cli::sweep::run_sweep;

use simlab::{demand, engine, graph, parameters, scheduler};

use dispatch::dispatch_command;
use params::{load_params, write_template};

fn main() {
    let cli = Cli::parse();
    dispatch::reject_multi_run_modes(&cli);
    dispatch::reject_unsupported_lab(&cli);
    cli::plan::refuse_other_modes(&cli);
    if handle_special_modes(&cli) {
        return;
    }
    let params = load_params(&cli);
    dispatch_command(&params, &cli);
}

fn handle_special_modes(cli: &Cli) -> bool {
    if cli.template {
        write_template();
        return true;
    }
    handle_analysis_modes(cli)
}

fn handle_analysis_modes(cli: &Cli) -> bool {
    if cli.interactive {
        cli::interactive::run();
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_flag_means_no_special_mode() {
        let cli = Cli::parse_from(vec!["simlab"]);
        assert!(!handle_special_modes(&cli));
    }
}
