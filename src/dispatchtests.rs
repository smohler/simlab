//! `dispatch.rs`'s tests, moved out when that file reached 317 raw lines against the
//! 250 limit (S-105a added three). Behavior-preserving: same `mod tests`, same
//! `use super::*`, only the bytes live in their own file — the `#[path]` shape `protocoltests.rs` used before it moved into `protocol/`
//! already uses.

use super::*;
    #[test]
    fn dispatch_benchmark_path() {
        let cli = Cli::parse_from(vec!["simlab", "--bench", "quick"]);
        assert!(should_run_benchmark(&cli));
    }

    #[test]
    fn dispatch_comparison_path() {
        let cli = Cli::parse_from(vec!["simlab", "--compare", "schedulers", "mct,fcfs"]);
        assert!(!cli.compare.is_empty());
        assert_eq!(cli.compare[0], "schedulers");
    }

    #[test]
    fn dispatch_sweep_param_path() {
        let cli = Cli::parse_from(vec!["simlab", "--sweep", "b2b_time=2,20"]);
        assert!(cli.sweep.is_some());
    }

    #[test]
    fn test_benchmark_types() {
        for bench_type in ["quick", "standard", "resilience", "priority", "transit", "backlog"] {
            let cli = Cli::parse_from(vec!["simlab", "--bench", bench_type]);
            assert!(should_run_benchmark(&cli));
        }
    }

    #[test]
    fn test_comparison_modes() {
        let cli_sched = Cli::parse_from(vec!["simlab", "--compare", "schedulers", "fcfs,sjf"]);
        assert_eq!(cli_sched.compare.len(), 2);
        assert_eq!(cli_sched.compare[0], "schedulers");

        let cli_conf = Cli::parse_from(vec!["simlab", "--compare", "configs", "a.json", "b.json"]);
        assert_eq!(cli_conf.compare.len(), 3);
        assert_eq!(cli_conf.compare[0], "configs");
    }

    #[test]
    fn test_validate_comparison_happy_paths() {
        let cli_sched = Cli::parse_from(vec!["simlab", "--compare", "schedulers", "fcfs,sjf"]);
        validate_comparison_args(&cli_sched);

        let cli_conf = Cli::parse_from(vec!["simlab", "--compare", "configs", "a.json", "b.json"]);
        validate_comparison_args(&cli_conf);
    }

    #[test]
    fn test_dispatch_benchmark_recognizes_types() {
        let cli = Cli::parse_from(vec!["simlab", "--bench", "quick"]);

        assert!(cli.bench.is_some());
        assert_eq!(cli.bench.as_ref().unwrap(), "quick");
    }

    #[test]
    fn test_run_benchmark_dispatch() {
        let params = parameters::Parameters::default();
        let cli = Cli::parse_from(vec!["simlab", "--bench", "quick"]);

        run_benchmark_by_type(&params, &cli, "quick");
    }

    /// Every mode that means "many runs" must be seen, and a plain run must not be.
    #[test]
    fn every_multi_run_mode_is_recognised_and_a_plain_run_is_not() {
        assert!(!is_multi_run_mode(&Cli::parse_from(vec!["simlab", "--fidelity", "local"])));
        for flag in ["--bench", "--sweep", "--curves", "--montecarlo", "--sensitivity"] {
            let cli = Cli::parse_from(vec!["simlab", flag, "quick"]);
            assert!(is_multi_run_mode(&cli), "{flag} is a multi-run mode");
        }
        assert!(is_multi_run_mode(&Cli::parse_from(vec!["simlab", "--interactive"])));
        assert!(is_multi_run_mode(&Cli::parse_from(vec!["simlab", "--compare", "schedulers", "a"])));
    }

    /// The mode that `handle_special_modes` answers before dispatch ever runs. It is
    /// the point of S-105a: the guard used to sit inside `dispatch_fidelity`, which it
    /// never reaches.
    #[test]
    fn the_modes_that_bypass_dispatch_are_the_ones_the_guard_now_sees() {
        let cli = Cli::parse_from(vec!["simlab", "--fidelity", "cloud", "--interactive"]);
        assert_ne!(cli.fidelity, Fidelity::Local);
        assert!(is_multi_run_mode(&cli), "--interactive under cloud must be refused");
    }

    /// A local run is never refused, whatever mode it is in — the guard is about the
    /// fidelity, and every one of these modes is a normal local invocation.
    #[test]
    fn a_local_run_in_a_multi_run_mode_is_untouched() {
        reject_multi_run_modes(&Cli::parse_from(vec!["simlab", "--bench", "quick"]));
        reject_multi_run_modes(&Cli::parse_from(vec!["simlab", "--sweep", "b2b_time=2,5"]));
        reject_multi_run_modes(&Cli::parse_from(vec!["simlab", "--interactive"]));
    }

    /// `--lab` is honored by a single run and by `--compare schedulers`, the two paths
    /// through `build_scenario`; everything that builds its own facility, or reaches for
    /// a fleet, is refused rather than run on the statistical lab under the lab's name.
    #[test]
    fn a_lab_conflicts_with_every_mode_that_builds_its_own_facility() {
        let lab = |extra: &[&str]| {
            let mut args = vec!["simlab", "--lab", "labs/small.toml"];
            args.extend_from_slice(extra);
            lab_conflict(&Cli::parse_from(args))
        };
        assert_eq!(lab(&[]), None);
        assert_eq!(lab(&["--compare", "schedulers", "random,edf"]), None);
        for extra in [&["--bench", "quick"][..], &["--sweep", "b2b_time=2,5"], &["--interactive"],
                      &["--compare", "configs", "a.json", "b.json"], &["--fidelity", "cloud"], &["--detach"]] {
            assert!(lab(extra).is_some(), "{extra:?} must be refused");
        }
    }

    #[test]
    fn test_expected_args_lookup() {
        assert_eq!(expected_args_for_mode("schedulers"), 2);
        assert_eq!(expected_args_for_mode("configs"), 3);
        assert_eq!(expected_args_for_mode("invalid"), 0);
    }
