//! Inputs a run ACCEPTED and cannot apply — the flags and fields whose whole failure
//! mode is looking applied.
//!
//! Split out of `args.rs` at S-122: that file stood at 274 of the 250-LOC limit and the
//! failure-rate note put it at 305. Behavior-preserving move — `inert_clock_note`,
//! `warn_inert_clocks` and their tests are unchanged, only relocated; the rate note is
//! the new arrival, and it belongs beside them rather than becoming its own mechanism.

use simlab::fidelity::Fidelity;
use simlab::protocol::QUEUE_ENV;
use super::args::Cli;

/// A value, not an inline `eprintln!`, so a test can pin the wording. The old
/// text said `--time-factor` had "no effect", which stopped being true when the
/// flag started selecting `transport::Real` over `Virtual`; this names WHERE it
/// is inert instead.
fn inert_clock_note(level: &str, flag: &str) -> String {
    format!("Warning: --fidelity {level} runs in one process on one clock; \
             {flag} applies to a distributed run, ignored here")
}

/// An in-process run has one clock, so there is no second one to scale against.
/// Warn rather than accept silently: a time factor that LOOKS applied but is not
/// is the failure mode the two-clocks decision exists to prevent.
pub fn warn_inert_clocks(cli: &Cli) {
    if cli.fidelity != Fidelity::Local {
        return;
    }
    let level = cli.fidelity.name();
    if cli.time_factor.is_some() {
        eprintln!("{}", inert_clock_note(level, "--time-factor"));
    }
    if cli.time_budget.is_some() {
        eprintln!("{}", inert_clock_note(level, "--time-budget"));
    }
}

/// S-122, the same class as the clocks above. Under `cloud` the DEVICES draw their own
/// failures — `Cloud::fails` returns false by design, one facility with one generator — so
/// the facility's `fail_rate` reaches them only through the fleet THIS run bakes. Addressing
/// an already-deployed fleet through `SIMLAB_QUEUE` it reaches nothing: that fleet was
/// generated with its own `FAIL_RATE`, so a facility at 0.3 against a fleet built at 0
/// reroutes never and reads as perfectly reliable.
pub fn warn_inert_failure_rate(cli: &Cli, fail_rate: f64) {
    if let Some(note) = inert_rate_note(cli, fail_rate, std::env::var(QUEUE_ENV).ok()) {
        eprintln!("{note}");
    }
}

/// The decision and the wording, with the environment passed IN: a test that had to set
/// `SIMLAB_QUEUE` to reach this would race every other test in the binary.
///
/// `None` for a local run (no devices), for a facility modelling no failures, and for a run
/// with no queue to address — the last because that run BAKES the rate it was given into the
/// fleet it builds. It never says "no effect": the local twin behind `Discovery cost` draws
/// at this rate either way, so what is inert is whose rate the DEVICES use.
fn inert_rate_note(cli: &Cli, fail_rate: f64, queue: Option<String>) -> Option<String> {
    let queue = queue?;
    if cli.fidelity == Fidelity::Local || fail_rate <= 0.0 {
        return None;
    }
    Some(format!(
        "Warning: --fidelity {} draws its failures in the DEVICES; fail_rate {fail_rate} applies \
         to a fleet this run builds, and the fleet at {queue} was built with its own FAIL_RATE, \
         which is the one in force", cli.fidelity.name()))
}

// Tests inline rather than in an `inerttests.rs`: `src/cli/` is at 16 files, its limit.
#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    /// S-19: the flag is no longer a no-op, it selects the clock. The message must
    /// say where it is inert, and must NOT claim it has no effect.
    #[test]
    fn the_inert_note_names_the_level_and_not_no_effect() {
        let note = inert_clock_note("local", "--time-factor");
        assert!(note.contains("local") && note.contains("--time-factor"), "{note}");
        assert!(!note.contains("no effect"), "stale wording: {note}");
    }

    #[test]
    fn inert_clocks_under_local_still_resolve() {
        let cli = Cli::parse_from(vec!["simlab", "--time-factor", "5"]);
        warn_inert_clocks(&cli);
        assert_eq!(cli.time_factor(), 5.0);
    }

    #[test]
    fn the_clock_flags_reach_the_accessors_when_given() {
        let cli = Cli::parse_from(vec![
            "simlab", "--fidelity", "cloud", "--time-factor", "5", "--time-budget", "90",
        ]);
        assert_eq!((cli.time_factor(), cli.time_budget_secs()), (5.0, 90));
        warn_inert_clocks(&cli); // cloud: the clocks are live, so no note
    }

    fn cloud() -> Cli {
        Cli::parse_from(vec!["simlab", "--fidelity", "cloud"])
    }

    /// The queue is the whole condition: without one, `fidelity::spec` bakes this rate
    /// into the fleet the run brings up, so it is live and the note would be a lie.
    #[test]
    fn no_queue_means_the_rate_is_baked_and_nothing_is_said() {
        assert_eq!(inert_rate_note(&cloud(), 0.3, None), None);
    }

    #[test]
    fn a_local_run_and_a_reliable_facility_say_nothing_either() {
        let local = Cli::parse_from(vec!["simlab"]);
        let queue = || Some("http://127.0.0.1:8000".to_string());
        assert_eq!(inert_rate_note(&local, 0.3, queue()), None);
        assert_eq!(inert_rate_note(&cloud(), 0.0, queue()), None);
    }

    /// Names the queue, the level, and whose rate is in force — and not "no effect",
    /// because the `Discovery cost` twin still draws at it.
    #[test]
    fn the_rate_note_names_the_fleet_and_who_owns_the_rate() {
        let note = inert_rate_note(&cloud(), 0.3, Some("http://127.0.0.1:8000".into()))
            .expect("cloud + queue + a positive rate is the inert case");
        for want in ["cloud", "http://127.0.0.1:8000", "0.3", "FAIL_RATE", "in force"] {
            assert!(note.contains(want), "the note must name '{want}': {note}");
        }
        assert!(!note.contains("no effect"), "stale wording: {note}");
    }
}
