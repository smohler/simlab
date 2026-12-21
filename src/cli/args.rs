use clap::Parser;
use simlab::fidelity::{self, Fidelity, deploy};
use std::path::PathBuf;

// Both clock defaults now live in the library (`protocol.rs`) and are re-exported here,
// so every call site is unchanged: the /api/simulate route needs the same two values and
// cannot see `cli`, which is `main.rs`'s child rather than the library's.
pub use simlab::protocol::{DEFAULT_TIME_BUDGET_SECS, DEFAULT_TIME_FACTOR};

#[derive(Parser, Debug)]
#[command(
    name = "simlab",
    version,
    about = "Simulate instrument distribution across lab benches"
)]
pub struct Cli {
    /// Path to a JSON parameters file
    #[arg(short, long)]
    pub params: Option<PathBuf>,

    /// Write a template parameters file, simlab_params.json, to the current directory
    #[arg(short = 't', long = "template")]
    pub template: bool,

    /// Verbose output (show simulation logs)
    #[arg(short, long)]
    pub verbose: bool,

    /// Random seed for reproducibility
    #[arg(short, long, default_value_t = 42)]
    pub seed: u64,

    /// Distribution balance: 0.0 = intra (mixed per bench), 1.0 = inter (benches specialize).
    /// Unset leaves the params-file / default value alone.
    #[arg(short = 'd', long)]
    pub dist_balance: Option<f64>,

    /// Run a minimal lab on one bench, one instrument per class of the random layout: storage,
    /// single/long, multi/short, multi/long and trash, and single/short when --node-ratios gives
    /// it a share
    #[arg(long)]
    pub simple: bool,

    /// Run on the lab declared in this TOML manifest — every bench, every named
    /// instrument, each instrument's own processing time — instead of the statistical
    /// facility. It replaces bpa_num, ipb_num, dist_balance and node_type_ratios (and
    /// i2i_time/b2b_time when its [transit] says so); demand, scheduler and failures
    /// still come from the parameters. Examples: labs/small.toml, labs/large.toml
    #[arg(long, value_name = "FILE",
          conflicts_with_all = ["simple", "dist_balance", "node_ratios", "facility_size"])]
    pub lab: Option<PathBuf>,

    /// Schedule the experiment graphs in this JSON file instead of generating
    /// demand. REPLACES total_experiments and the random complexity draws. The file is
    /// { "experiments": [ ... ] }; a step's kind is a class name (Single/Short,
    /// Single/Long, Multi/Short, Multi/Long, Storage, Trash); the old words such as liquid or
    /// incubate are refused. "measure": [] leaves an experiment with no measurement stage.
    #[arg(long, value_name = "FILE")]
    pub experiments: Option<PathBuf>,

    /// Queueing algorithm, overriding the params file (34 available; an unknown
    /// name is an error listing them all). `planned:<rule>` (e.g. planned:srtf)
    /// plans the day with the rule, then follows that timetable through failures;
    /// `replanned:<rule>` also plans the rest of the day again with it at each failure;
    /// `reinserted:<rule>` moves only the failed instrument's work at each failure, each step
    /// where inserting it costs least; `planned-nd:` and `reinserted-nd:` follow those two plans
    /// non-delay (never idle while a plate waits); `<form>cpsat` plans with CP-SAT (cpsat feature)
    #[arg(long, value_name = "NAME")]
    pub scheduler: Option<String>,

    /// Write the per-step timetable (instrument, start, end) here as JSON
    #[arg(long, value_name = "FILE")]
    pub schedule: Option<PathBuf>,

    /// Minimum samples per experiment for complexity distribution
    #[arg(long)]
    pub samples_min: Option<usize>,

    /// Maximum samples per experiment for complexity distribution
    #[arg(long)]
    pub samples_max: Option<usize>,

    /// Minimum steps per experiment for complexity distribution
    #[arg(long)]
    pub steps_min: Option<usize>,

    /// Maximum steps per experiment for complexity distribution
    #[arg(long)]
    pub steps_max: Option<usize>,

    /// Parameter sweep: dist_balance=N (N steps) or param=v1,v2,v3 or param=min:max:step
    #[arg(long)]
    pub sweep: Option<String>,

    /// Show trait-based node classification (capacity and duration)
    #[arg(long)]
    pub show_traits: bool,

    /// Benchmark type: quick, standard, resilience, priority, transit, backlog
    #[arg(long)]
    pub bench: Option<String>,

    /// Facility size override: small (18 inst), medium (100 inst), large (216 inst)
    #[arg(long)]
    pub facility_size: Option<String>,

    /// Number of iterations for benchmark (default: 1, use 5-10 for stable results)
    #[arg(long, default_value_t = 1)]
    pub bench_iterations: usize,

    /// Experiments per run for `--bench quick|standard` (default: 200, 0 = the full week);
    /// the resilience/priority/transit/backlog analyses use the parameters' own count
    #[arg(long, default_value_t = 200)]
    pub bench_experiments: usize,

    /// Compare mode: 'schedulers <list>' or 'configs <file1> <file2>'
    #[arg(long, num_args = 1..=3)]
    pub compare: Vec<String>,

    /// Output format for comparison/sweep results
    #[arg(long, value_name = "FORMAT")]
    pub output: Option<String>,

    /// Generate SVG plot of sweep results (saves sweep_plot.svg in the current directory)
    #[arg(long)]
    pub plot: bool,


    /// Sensitivity analysis: test parameter at multiple scaling factors
    #[arg(long)]
    pub sensitivity: Option<String>,

    /// Scaling factors for sensitivity analysis (comma-separated, e.g., 0.1,1.0,10.0)
    #[arg(long, value_delimiter = ',')]
    pub factors: Option<Vec<f64>>,


    /// Start interactive REPL mode for parameter exploration
    #[arg(long)]
    pub interactive: bool,

    /// Plot exec/util curves vs instrument count per param value (e.g., samples=1,2,4,8; 'list' for options)
    #[arg(long)]
    pub curves: Option<String>,

    /// Monte-Carlo: sample a parameter from a distribution, plot outcome spread (e.g., samples=beta:2,5,1,8)
    #[arg(long)]
    pub montecarlo: Option<String>,

    /// Number of Monte-Carlo replications (draws) for --montecarlo
    #[arg(long, default_value_t = 5000)]
    pub reps: usize,

    /// Run the same lab and work on N seeds, from --seed up, and print each figure's mean and
    /// range (a single run, or --compare schedulers)
    #[arg(long, value_name = "N", default_value_t = 1)]
    pub seeds: u64,

    /// Override the random layout's instrument mix (comma-separated: Storage, Single/Long,
    /// Multi/Short, Multi/Long, Trash, and optionally Single/Short, 0 when left out).
    /// Must sum to 1.0. Example: --node-ratios 0.3,0.2,0.2,0.1,0.1,0.1
    #[arg(long, value_delimiter = ',')]
    pub node_ratios: Option<Vec<f64>>,

    /// Override the weights of the step classes a generated experiment draws from
    /// (comma-separated: Single/Long, Multi/Short, Multi/Long, and optionally Single/Short, 0 when
    /// left out). Each is non-negative, not all
    /// zero; the lab must hold an instrument of every class weighted above 0 or the run is
    /// refused. Ignored for an --experiments file. Example: --class-mix 1,0,0
    #[arg(long, value_delimiter = ',')]
    pub class_mix: Option<Vec<f64>>,

    /// Submit the generated experiments as one batch at this minute, none arriving after (a
    /// day's work collected and run together); the run then reports its makespan. With no
    /// minute: when the lab first opens (open_hour; 480 under the default 08:00 to 18:00)
    #[arg(long, value_name = "MINUTE", num_args = 0..=1, conflicts_with = "experiments")]
    pub day_batch: Option<Option<f64>>,

    /// Where the simulation actually runs: local (in-process) or cloud (the
    /// container fleet, via the netbridge subprocess). An unknown value is an
    /// error naming both — never a silent fallback.
    #[arg(long, default_value = "local", value_parser = fidelity::parse)]
    pub fidelity: Fidelity,

    /// Real milliseconds per simulated minute (default 1.0). Inert under
    /// --fidelity local, which warns rather than pretending to apply it.
    #[arg(long, value_name = "MS")]
    pub time_factor: Option<f64>,

    /// Wall-clock seconds a run may take before N is clamped (default: unbounded).
    /// A run that hits it stops admitting arrivals, finishes the work already admitted,
    /// and says how many of N got in. Inert under --fidelity local, which warns rather
    /// than pretending to apply it.
    #[arg(long, value_name = "SECS")]
    pub time_budget: Option<u64>,

    /// Drive the container fleet's lifecycle instead of running a simulation:
    /// build | up | status | down. `up` LEAVES the fleet running, so the caller
    /// owes a `down` — that is the difference from --fidelity cloud, which takes
    /// its own fleet down from a drop guard.
    #[arg(long, value_name = "VERB", value_parser = deploy::parse)]
    pub deploy: Option<deploy::Verb>,

    /// Run in a container against the fleet that is already up, and return at once, so
    /// the run outlives this terminal (and, over ssh, this session). Requires
    /// --fidelity cloud and a deployed fleet; follow it with
    /// `docker exec floci-aws-eks-simlab kubectl -n simlab logs -f job/simlab-host`.
    #[arg(long)]
    pub detach: bool,

    #[command(flatten)]
    pub sizing: super::sizing::SizingArgs,

    #[command(flatten)]
    pub plan: super::plan::PlanArgs,
}

impl Cli {
    /// The clock flags stay `Option` so "not given" is distinguishable from "given
    /// the default" — that difference is the entire warning below.
    pub fn time_factor(&self) -> f64 {
        self.time_factor.unwrap_or(DEFAULT_TIME_FACTOR)
    }

    pub fn time_budget_secs(&self) -> u64 {
        self.time_budget.unwrap_or(DEFAULT_TIME_BUDGET_SECS)
    }
}

pub fn template_path() -> PathBuf {
    output_path("simlab_params.json")
}

/// Where a file the CLI writes (the template, a plot) goes: the current directory, as
/// every other command-line tool does. It was `~/Downloads`, a folder only a desktop has.
pub fn output_path(name: &str) -> PathBuf {
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fidelity_defaults_to_local_and_the_clocks_default_lazily() {
        let cli = Cli::parse_from(vec!["simlab"]);
        assert_eq!(cli.fidelity, Fidelity::Local);
        assert!(cli.time_factor.is_none() && cli.time_budget.is_none());
        assert_eq!(cli.time_factor(), DEFAULT_TIME_FACTOR);
        assert_eq!(cli.time_budget_secs(), DEFAULT_TIME_BUDGET_SECS);
    }

    #[test]
    fn every_advertised_fidelity_is_accepted_on_the_command_line() {
        for name in fidelity::NAMES {
            let cli = Cli::parse_from(vec!["simlab", "--fidelity", name]);
            assert_eq!(cli.fidelity.name(), name);
        }
    }

    /// Clap must refuse the value, not default it — and the message has to name
    /// both so a typo is self-correcting.
    #[test]
    fn an_unknown_fidelity_fails_parsing_and_names_both_values() {
        let e = Cli::try_parse_from(vec!["simlab", "--fidelity", "bogus"])
            .expect_err("'bogus' must not parse")
            .to_string();
        for name in fidelity::NAMES {
            assert!(e.contains(name), "the parse error must list '{name}': {e}");
        }
    }

}
