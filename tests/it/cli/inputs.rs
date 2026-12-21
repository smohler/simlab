//! A rule's inputs at the two front doors (rebuild slice 3, `scheduler::inputs`).
//!
//! - An experiment FILE that lacks a label its rule ranks on is refused BY NAME, through the
//!   path every front end shares (`protocol::scenario`: the page and the HTTP route) and through
//!   `simlab --experiments`. Before slice 3 each of these files ran, on a stand-in.
//! - A file that DECLARES the label runs, and the label it declared is the one the run read.
//! - A GENERATED run that switched a stream on for its rule says so in the CLI summary.
//!
//! Written against APIs that predate slice 3 (`protocol::scenario`, `engine::run`, the binary)
//! so the same file shows the old code running what the new code refuses.

use simlab::parameters::Parameters;
use std::process::Command;

/// Two one-step experiments; neither declares a deadline, a priority, tickets or a period.
const BARE: &str = r#"{"experiments":[
    {"samples":1,"steps":[{"kind":"Single/Long","samples":[0],"deps":[]}]},
    {"samples":1,"submit_time":5.0,"steps":[{"kind":"Single/Long","samples":[0],"deps":[]}]}]}"#;

fn scenario(rule: &str, text: &str) -> Result<usize, String> {
    let mut p = Parameters { scheduler_type: rule.to_string(), ..Default::default() };
    simlab::protocol::scenario(&mut p, text, None, 42).map(|(_, events)| events.len())
}

#[test]
fn a_file_without_a_label_its_rule_ranks_on_is_refused_by_name() {
    let cases = [
        ("edf", "edf needs a deadline on every experiment; 2 of 2 have none (ids 0, 1); declare \"deadline\" in the file"),
        ("dms", "dms needs a deadline on every experiment; 2 of 2 have none (ids 0, 1); declare \"deadline\" in the file"),
        ("priority", "priority needs a priority on every experiment; 2 of 2 have none (ids 0, 1); declare \"priority\" in the file"),
        ("multilevel", "multilevel needs a class (or a priority) on every experiment; 2 of 2 have none (ids 0, 1); declare \"class\" in the file"),
        ("lottery", "lottery needs tickets on every experiment; 2 of 2 have none (ids 0, 1); declare \"tickets\" in the file"),
        ("wfq", "wfq needs tickets on every experiment; 2 of 2 have none (ids 0, 1); declare \"tickets\" in the file"),
    ];
    for (rule, why) in cases {
        assert_eq!(scenario(rule, BARE), Err(why.to_string()), "{rule}");
    }
    let rms = scenario("rms", BARE).unwrap_err();
    assert!(rms.starts_with("rms needs a period: no experiment in the file declares one, so rms has nothing to order"), "{rms}");
    assert_eq!(scenario("fcfs", BARE), Ok(2), "a rule that ranks on no label runs the same file");
}

/// The ids are the FILE's indices even when arrival order differs from file order.
#[test]
fn the_refusal_names_experiments_by_their_place_in_the_file() {
    let text = r#"{"experiments":[
        {"samples":1,"submit_time":50.0,"deadline":900.0,"steps":[{"kind":"Single/Long","samples":[0],"deps":[]}]},
        {"samples":1,"submit_time":0.0,"steps":[{"kind":"Single/Long","samples":[0],"deps":[]}]}]}"#;
    assert_eq!(scenario("edf", text).unwrap_err(), "edf needs a deadline on every experiment; 1 of 2 have none (ids 1); declare \"deadline\" in the file");
}

/// Declared tickets and periods reach the events the rule reads, and nothing is reported as
/// supplied for them: the file's labels are the person's own.
#[test]
fn declared_tickets_and_periods_are_what_the_run_reads() {
    let text = r#"{"experiments":[
        {"samples":1,"tickets":300,"period":60.0,"task":"assay","steps":[{"kind":"Single/Long","samples":[0],"deps":[]}]},
        {"samples":1,"submit_time":60.0,"tickets":100,"period":60.0,"task":"assay","steps":[{"kind":"Single/Long","samples":[0],"deps":[]}]}]}"#;
    let mut p = Parameters { scheduler_type: "lottery".into(), ..Default::default() };
    let (g, events) = simlab::protocol::scenario(&mut p, text, None, 42).expect("a file declaring tickets runs under lottery");
    assert_eq!(events.iter().map(|e| (e.tickets, e.period)).collect::<Vec<_>>(), [(Some(300), Some(60.0)), (Some(100), Some(60.0))]);
    let r = simlab::engine::run(&g, &p, &events, 42, &*simlab::scheduler::from_name("lottery"));
    assert!(r.inputs.is_empty(), "declared labels are not supplied: {:?}", r.inputs);
}

fn cli(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_simlab")).args(args).output().expect("the simlab binary runs")
}

#[test]
fn the_cli_refuses_the_file_and_exits_non_zero() {
    let path = std::env::temp_dir().join(format!("simlab-inputs-{}.json", std::process::id()));
    std::fs::write(&path, BARE).expect("temp file");
    let file = path.to_str().expect("utf-8 path");
    let refused = cli(&["--experiments", file, "--scheduler", "edf"]);
    let ran = cli(&["--experiments", file, "--scheduler", "fcfs"]);
    let _ = std::fs::remove_file(&path);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success() && stderr.contains("edf needs a deadline on every experiment"), "{stderr}");
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
}

/// A generated lottery run draws tickets because lottery ranks on them, and the summary says
/// so; fcfs ranks on nothing and its summary has no such section.
#[test]
fn a_generated_run_says_what_it_supplied_in_the_summary() {
    let out = cli(&["--scheduler", "lottery", "-s", "42"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Inputs supplied:\n  tickets: drawn from [1, 100) for 900 of 900 experiments, because lottery ranks on tickets"), "{stdout}");
    let plain = String::from_utf8_lossy(&cli(&["-s", "42"]).stdout).to_string();
    assert!(!plain.contains("Inputs supplied"), "{plain}");
}

/// The inputs report names the rule that RAN (rebuild slice 5b): a week drawn for fcfs carries
/// no tickets, so lottery run on it reports its tickets as a stand-in for every experiment and
/// claims no stream was drawn for it, though `params.scheduler_type` still says fcfs. Before 5b
/// the report described `params.scheduler_type` (fcfs: nothing to report) whatever ran.
#[test]
fn the_inputs_report_describes_the_rule_that_ran() {
    let p = Parameters { total_experiments: 20, ..Default::default() };
    let g = simlab::graph::Graph::build(&p);
    let events = simlab::demand::generate(&p, 42);
    let r = simlab::engine::run(&g, &p, &events, 42, &*simlab::scheduler::from_name("lottery"));
    assert_eq!(r.inputs.len(), 1, "{:?}", r.inputs);
    assert_eq!((r.inputs[0].input, r.inputs[0].source, r.inputs[0].experiments), (simlab::scheduler::inputs::Input::Tickets, simlab::scheduler::inputs::Source::StandIn, 20));
}

/// rms orders recurring tasks by period; a generated week with none has nothing for it to order,
/// so the CLI refuses by name (rebuild slice 7a) instead of running it on a stand-in.
#[test]
fn the_cli_refuses_rms_on_a_week_with_no_recurring_task() {
    let refused = cli(&["--scheduler", "rms"]);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success() && stderr.contains("no periodic tasks: rms has nothing to order"), "{stderr}");
    assert!(cli(&["--scheduler", "edf"]).status.success(), "a rule that reads a label every run has still runs");
}

/// rms on an experiments FILE that declares periods is the input it is defined for; the
/// generated-week refusal must not fire there.
#[test]
fn the_cli_runs_rms_on_a_file_that_declares_periods() {
    let file = std::env::temp_dir().join("simlab_rms_periods.json");
    std::fs::write(&file, r#"{"experiments":[
        {"samples":1,"task":"a","period":100.0,"deadline":100.0,"steps":[{"kind":"Single/Long","samples":[0],"deps":[]}]},
        {"samples":1,"task":"b","period":200.0,"deadline":200.0,"submit_time":5.0,"steps":[{"kind":"Single/Long","samples":[0],"deps":[]}]}]}"#).unwrap();
    let run = cli(&["--scheduler", "rms", "--experiments", file.to_str().unwrap()]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{stderr}");
}

/// The refusal judges the FINAL rule, so `--params` agrees with `--scheduler`.
#[test]
fn the_cli_refuses_rms_chosen_in_a_params_file() {
    let file = std::env::temp_dir().join("simlab_rms_params.json");
    std::fs::write(&file, r#"{"scheduler_type":"rms"}"#).unwrap();
    let run = cli(&["--params", file.to_str().unwrap()]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && stderr.contains("no periodic tasks"), "{stderr}");
}

/// The refusal belongs to a single run on a generated week: a comparison, a bench and a deploy
/// verb run for every rule (or none), so a rms in the list or in `--scheduler` must not stop them.
#[test]
fn rms_does_not_stop_the_comparison_paths() {
    let compared = cli(&["--scheduler", "rms", "--compare", "schedulers", "fcfs,rms"]);
    assert!(compared.status.success(), "{}", String::from_utf8_lossy(&compared.stderr));
    let deploy = cli(&["--scheduler", "rms", "--deploy", "status"]);
    assert!(!String::from_utf8_lossy(&deploy.stderr).contains("no periodic tasks"));
}

/// The single-rule analyses (rebuild slice 12) used to print no inputs line and run rms on a week
/// with nothing for it to order. They now refuse that week by name and say once what the rule was
/// given, as a single run's summary does.
#[test]
fn the_single_rule_analyses_refuse_and_announce_like_a_single_run() {
    let refused = cli(&["--scheduler", "rms", "--sweep", "fail_rate=0.01,0.02"]);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success() && stderr.contains("no periodic tasks: rms has nothing to order"), "{stderr}");
    let told = cli(&["--scheduler", "lottery", "--sweep", "fail_rate=0.01,0.02"]);
    let stderr = String::from_utf8_lossy(&told.stderr);
    assert!(told.status.success(), "{stderr}");
    assert!(stderr.contains("Inputs supplied, for every run of this analysis:") && stderr.contains("tickets: drawn from"), "{stderr}");
}

/// A contended week generated for fcfs: it carries deadlines (live by default) but no tickets,
/// priority, class or period, so a rule that ranks on one of those meets a missing label.
fn contended() -> (simlab::graph::Graph, Parameters, Vec<simlab::demand::DemandEvent>) {
    let p = Parameters { bpa_num: 1, ipb_num: 5, total_experiments: 120, sim_duration: Some(900.0), fail_rate: 0.0, ..Default::default() };
    let g = simlab::graph::Graph::build(&p);
    let events = simlab::demand::generate(&p, 42);
    (g, p, events)
}

/// What a run did, to the minute: every experiment's finish and the averages.
fn fingerprint(rule: &str, events: &[simlab::demand::DemandEvent]) -> (Vec<f64>, [f64; 3]) {
    let (g, p, _) = contended();
    let r = simlab::engine::run(&g, &p, events, 42, &*simlab::scheduler::from_name(rule));
    (r.experiments.iter().map(|o| o.finish).collect(), [r.avg_time, r.avg_idle_time, r.avg_backlog_time])
}

type Event = simlab::demand::DemandEvent;

/// The contended week with a label given to the odd experiments (`real`) and the even ones left
/// without it, and the same week with the even ones given `fill`, the value the sentence names.
fn halves(real: fn(&mut Event), fill: fn(&mut Event)) -> (Vec<Event>, Vec<Event>) {
    // Deadlines are live at the default config, so the even half has one to remove; the other
    // labels are off by default and already absent.
    let (_, _, bare) = contended();
    let make = |f: fn(&mut Event)| bare.iter().cloned().map(|mut e| { if e.experiment_id % 2 == 1 { real(&mut e) } else { f(&mut e) } e }).collect();
    (make(|e| e.deadline = None), make(fill))
}

/// Each sentence `Results.inputs` prints for a missing label is what the rule then does: running
/// the rule on a week where half the experiments lack the label equals running it with the value
/// the sentence names given to that half (`scheduler::inputsreport::stand_in_for`). The labelled
/// half is real, so a wrong value (not "after every one that has one", not the bottom) moves the
/// result. The last assertion pins that the week is contended enough for that to be visible.
#[test]
fn what_the_inputs_report_says_a_rule_did_with_a_missing_label_is_what_it_did() {
    let same = |rule: &str, (missing, filled): (Vec<Event>, Vec<Event>), what: &str| assert_eq!(fingerprint(rule, &missing), fingerprint(rule, &filled), "{rule}: {what}");
    for rule in ["lottery", "stride", "cfs", "wfq"] {
        same(rule, halves(|e| e.tickets = Some(7), |e| e.tickets = Some(1)), "one ticket each, an equal share");
    }
    for rule in ["edf", "dms", "llf"] {
        same(rule, halves(|e| e.deadline = e.deadline.map(|d| d - 30.0), |e| e.deadline = Some(f64::MAX)), "no deadline is infinite: after every experiment that has one");
    }
    same("priority", halves(|e| e.priority = Some(3), |e| e.priority = Some(0)), "priority 0, the lowest");
    same("multilevel", halves(|e| e.class = Some(1), |e| e.class = Some(2)), "the bottom class");
    same("mlfq", halves(|e| e.priority = Some(1), |e| e.priority = Some(10)), "the top level");
    let (_, _, bare) = contended();
    assert_eq!(fingerprint("rms", &bare), fingerprint("fcfs", &bare), "rms: no recurring task is background work, FIFO");
    let (missing, wrong) = halves(|e| e.tickets = Some(7), |e| e.tickets = Some(50));
    assert_ne!(fingerprint("lottery", &missing), fingerprint("lottery", &wrong), "the week is contended enough for tickets to matter");
}
