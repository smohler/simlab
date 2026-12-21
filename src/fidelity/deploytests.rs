//! The offline half of S-105b: the verb table and what each verb reports.
//!
//! The wire half is the ticket's own check — build → up → status → down against real
//! docker — and it cannot be a unit test: every verb spawns `netbridge`, and `up` leaves
//! a fleet running on purpose.

use super::*;

/// `--deploy build|up|status|down`: each name round-trips, the `as usize` index into
/// [`VERBS`] holds only while the variants stay in lifecycle order, each verb spawns its
/// own guest flag, and `--detach` is NOT a fifth verb (S-101b) — these four are the
/// fleet's lifecycle, mirrored in the web UI.
#[test]
fn the_four_verbs_round_trip_in_lifecycle_order_with_their_own_guest_flags() {
    let names: Vec<&str> = VERBS.iter().map(|v| parse(v).expect(v).name()).collect();
    assert_eq!(names, ["build", "up", "status", "down"]);
    let flags: Vec<&str> = VERBS.iter().map(|v| parse(v).unwrap().flag()).collect();
    assert_eq!(flags, ["--build", "--docker", "--status", "--down"]);
    assert_eq!(Verb::Up.flag(), bridge::UP, "the bring-up flag is not a second spelling");
    assert!(!flags.contains(&crate::fidelity::host::DETACH), "a verb spells the detach flag");
}

/// Refusal, not a fallback: "dwon" falling through to `down` would destroy a fleet.
#[test]
fn an_unknown_verb_is_refused_and_names_all_four() {
    let e = parse("dwon").expect_err("not a verb");
    assert!(VERBS.iter().all(|name| e.contains(name)), "{e}");
}

/// A count only where there is one ("0 devices up" after `build` reads like a failed
/// bring-up), and `down` says where the run's record went: deleting the cluster deletes
/// every pod's stdout, so the archive is all that is left of it.
#[test]
fn only_the_verbs_with_a_count_report_one_and_down_says_the_stamps_outlive_it() {
    let rec = Record { containers_up: 7, startup_secs: 3.5, ..Default::default() };
    assert_eq!(describe(Verb::Up, &rec), "Fleet: 7 devices up in 3.5s of REAL time");
    assert_eq!(describe(Verb::Status, &rec), "Fleet: 7 devices up");
    for quiet in [Verb::Build, Verb::Down] {
        assert!(!describe(quiet, &rec).contains('7'), "{}", describe(quiet, &rec));
    }
    let line = describe(Verb::Down, &Record::default());
    assert!(line.contains("stamps and logs") && line.contains("target/fleet/archive"), "{line}");
}

/// S-174: the two verbs that block for minutes say so, with the count, and say which one
/// leaves a fleet behind; the two that answer immediately say nothing.
#[test]
fn only_the_minutes_long_verbs_announce_themselves() {
    let up = announcement(Verb::Up, 20).expect("a bring-up blocks for minutes");
    let build = announcement(Verb::Build, 20).expect("an image build blocks for minutes");
    assert!(up.contains("20 devices") && up.contains("minutes") && up.contains("left running"), "{up}");
    assert!(build.contains("20 devices") && build.contains("nothing will be running"), "{build}");
    assert!(!up.contains("containers") && !build.contains("containers"), "devices share pods now");
    for quick in [Verb::Status, Verb::Down] {
        assert_eq!(announcement(quick, 20), None, "{} answers immediately", quick.name());
    }
}

/// S-104a: the policy is resolved at the deploy BOUNDARY, before anything is staged or
/// built. The error naming the scheduler (rather than `netbridge`) proves the refusal came first.
#[test]
fn an_unknown_policy_is_refused_before_any_fleet_is_staged() {
    let params = crate::parameters::Parameters { scheduler_type: "gredy".into(), ..Default::default() };
    let spec = crate::fidelity::spec(&params, 7, 1.0, 60).unwrap();
    let why = run(Verb::Build, &[], &spec).expect_err("'gredy' is not a policy");
    assert!(why.contains("gredy") && !why.contains("netbridge"), "{why}");
}
