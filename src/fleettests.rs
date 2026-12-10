//! [`super`]'s tests. The two dispatch arms exit the process and spawn `netbridge`, so what is
//! pinned here is the half that returns a value: which `--detach` invocations are refused, and
//! that each refusal says what to do instead.

use super::*;

fn cli(args: &[&str]) -> Cli {
    let mut argv = vec!["simlab"];
    argv.extend_from_slice(args);
    Cli::parse_from(argv)
}

/// The one accepted shape. `--fidelity cloud --detach` with nothing else is the whole feature,
/// so a refusal here would make it unreachable.
#[test]
fn a_cloud_detach_on_its_own_is_accepted() {
    assert_eq!(detach_misuse(&cli(&["--fidelity", "cloud", "--detach"])), None);
}

/// A local run is in this process already. Refused rather than ignored: running in the
/// foreground anyway is the exact failure the flag exists to prevent, and it only becomes
/// visible hours later when the terminal closes and takes the run with it.
#[test]
fn detaching_a_local_run_is_refused_and_names_the_fidelity_it_needs() {
    let why = detach_misuse(&cli(&["--detach"])).expect("local cannot detach");
    assert!(why.contains("--fidelity cloud"), "{why}");
}

/// `--fidelity` defaults to local, so bare `--detach` is the likeliest way to reach that
/// refusal — and it must not be a silent no-op.
#[test]
fn detach_without_a_fidelity_at_all_is_the_local_refusal() {
    assert!(detach_misuse(&cli(&["--detach"])).is_some());
}

/// `--deploy` returns before the fidelity arms in `dispatch_command`, so combining them used
/// to mean doing the deploy and dropping `--detach` in silence. The refusal names the order.
#[test]
fn a_deploy_verb_and_a_detach_together_are_refused_naming_the_order() {
    let args = ["--fidelity", "cloud", "--deploy", "up", "--detach"];
    let why = detach_misuse(&cli(&args)).expect("two lifecycle asks in one command");
    assert!(why.contains("--deploy up"), "{why}");
    assert!(why.contains("then"), "the refusal must say what to do instead: {why}");
}

/// One container runs one simulation, so a detached sweep would silently be a detached single
/// run — the same reason `reject_multi_run_modes` refuses them for `--fidelity cloud` at all.
#[test]
fn a_detached_sweep_is_refused_because_one_container_runs_one_simulation() {
    let args = ["--fidelity", "cloud", "--detach", "--sweep", "b2b_time=2,20"];
    let why = detach_misuse(&cli(&args)).expect("a sweep is many runs");
    assert!(why.contains("--sweep"), "{why}");
}

/// Every multi-run mode, not just the one above: the list is `is_multi_run_mode`'s, and a mode
/// added there without being refused here is a sweep that quietly runs once.
#[test]
fn every_multi_run_mode_is_refused_when_detaching() {
    let modes: [&[&str]; 3] = [&["--bench", "quick"], &["--sweep", "b2b_time=2,20"], &["--interactive"]];
    for mode in modes {
        let mut args = vec!["--fidelity", "cloud", "--detach"];
        args.extend_from_slice(mode);
        assert!(detach_misuse(&cli(&args)).is_some(), "{mode:?} was allowed to detach");
    }
}
