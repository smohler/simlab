use super::*;
use crate::parameters::Parameters;

/// A fleet report a stub bridge can print verbatim. `containers_up` is substituted so
/// one fixture covers both the full fleet and the short one.
fn report_json(containers: usize) -> String {
    format!(r#"{{"containers_up":{containers},"startup_secs":4.25}}"#)
}

/// What `net/bridge` actually prints: the 2 fields the host reads plus the 6 it does
/// not. Every other test here drives a stub printing only the 2, which is how
/// `deny_unknown_fields` survived B-28 while breaking every real run (T-230).
const REAL_BRIDGE_JSON: &str = r#"{"containers_up":18,"startup_secs":4.25,
    "wall_clock_secs":0.0,"messages":0,"dropped":0,"latency":[],
    "requested_experiments":0,"experiments_run":0}"#;

/// The boundary is extra-field tolerant BY DESIGN: the guest owns the contract and
/// carries fields for B-32 that the host has no use for. Strictness here is a
/// guaranteed parse failure the moment either side grows.
#[test]
fn a_record_with_the_guests_extra_fields_still_parses() {
    let rec: Record = serde_json::from_str(REAL_BRIDGE_JSON).expect("extra fields are the norm");
    assert_eq!(rec.containers_up, 18, "3 benches x 6 instruments");
    assert_eq!(rec.startup_secs, 4.25, "REAL seconds, outside sim time");
}

fn small() -> (Parameters, Vec<DemandEvent>) {
    let p = Parameters { total_experiments: 30, ..Default::default() };
    let events = crate::demand::generate(&p, 7);
    (p, events)
}

fn spec_for(p: &Parameters) -> FacilitySpec {
    spec(p, 7, 1.0, 60).unwrap()
}

/// The spec is what the far side reconstructs the facility from, so a field that
/// silently stops being copied is a run the bridge cannot reproduce.
#[test]
fn the_spec_carries_the_resolved_window_the_seed_and_both_clocks() {
    let p = Parameters::default();
    let s = spec(&p, 11, 5.0, 90).unwrap();
    assert_eq!(s.sim_duration, p.duration(), "the RESOLVED window, not the raw Option");
    assert_eq!((s.seed, s.time_factor, s.time_budget_secs), (11, 5.0, 90));
    assert_eq!((s.bpa_num, s.ipb_num), (p.bpa_num, p.ipb_num));
    assert_eq!(s.storage_capacity, p.storage_capacity);
    assert_eq!((s.fail_rate, s.downtime, s.dist_balance), (p.fail_rate, p.downtime, p.dist_balance));
}

/// #135: the bridge draws a synthesized round's class by the host's step mix, so the staged
/// facility carries all four weights, Single/Short's included, and reads back the same.
#[test]
fn the_spec_carries_all_four_class_mix_weights() {
    let p = Parameters { class_mix: [2.0, 1.0, 0.0, 3.0], ..Default::default() };
    let text = serde_json::to_string(&spec_for(&p)).expect("serializes");
    assert!(text.contains(r#""class_mix":[2.0,1.0,0.0,3.0]"#), "{text}");
    let back: FacilitySpec = serde_json::from_str(&text).expect("reads back");
    assert_eq!(back.class_mix, p.class_mix);
}

/// `--fidelity local|cloud`: every advertised name round-trips, and — the anti-`from_name`
/// test — a typo is refused by name, because a mistyped fidelity that quietly ran in
/// memory makes the finding unattributable.
#[test]
fn every_fidelity_round_trips_and_an_unknown_one_names_both_values() {
    for name in NAMES {
        let f = parse(name).unwrap_or_else(|e| panic!("advertised '{name}' rejected: {e}"));
        assert_eq!(f.name(), name);
    }
    let e = parse("bogus").expect_err("'bogus' must not resolve");
    assert!(e.contains("bogus"), "{e}");
    for name in NAMES {
        assert!(e.contains(name), "the error must list '{name}': {e}");
    }
}

/// The local path is the untouched engine, not a re-implementation of it — and it reports
/// nothing a wire would: no clamp, no fleet, no poll floor, and (S-74) no discovery cost,
/// because local IS the term the cloud figure subtracts.
#[test]
fn local_fidelity_is_byte_identical_to_calling_the_engine_directly() {
    let (p, events) = small();
    let got = run(&p, &events, Fidelity::Local, &spec_for(&p)).expect("in-process never fails");
    let graph = crate::graph::Graph::build(&p);
    let sched = crate::scheduler::from_name(&p.scheduler_type);
    let want = crate::engine::run(&graph, &p, &events, 7, &*sched);
    assert_eq!(format!("{:?}", got.results), format!("{want:?}"));
    assert!(got.clamp.is_none() && got.fleet.is_none() && got.floor.is_none() && got.discovery.is_none());
}

/// S-119: the transport's own idle floor is REPORTED when it is bigger than the work,
/// and silent when it is not. At `time_factor` 1 the fleet's 1000 ms poll interval is
/// 1000 simulated minutes per operation, against a default facility whose quickest
/// instrument averages tens of minutes — the metrics are then mostly the poll loop, and
/// a reader of "Avg idle time 700.0 min" had no way to know.
#[test]
fn a_poll_interval_longer_than_the_work_is_reported_beside_it() {
    let p = Parameters::default();
    // Set here rather than taken from `spec`, which since S-184 derives an interval that fits:
    // what `floor` reports is a property of the interval, not of what chose it.
    let mut slow = spec(&p, 7, 1.0, 60).unwrap();
    slow.poll_interval_ms = 1000;
    let seen = floor(&p, &slow).expect("1000 min of idle per operation");
    assert_eq!(seen.minutes, 1000.0, "1000 ms at 1 ms per simulated minute");
    assert!(seen.shortest < seen.minutes, "the floor swamps a {}-minute step", seen.shortest);

    let fast = FacilitySpec { poll_interval_ms: 1000, ..spec(&p, 7, 1000.0, 60).unwrap() };
    assert!(floor(&p, &fast).is_none(), "1 simulated minute of polling is not the finding");
    assert!(floor(&p, &spec(&p, 7, 0.0, 60).unwrap()).is_none(), "a zero factor is refused, not floored");
}

/// S-184: the interval a fleet is DEPLOYED with is derived from the shortest operation the
/// facility models, so the transport's own idle floor cannot swamp it. The default facility's
/// quickest instrument averages 5 minutes, so at `--time-factor 20` that is 100 real ms and
/// `floor` — the note this exists to silence — says nothing at all.
#[test]
fn the_poll_interval_is_derived_from_the_shortest_operation_and_the_clock() {
    let p = Parameters::default();
    assert_eq!(spec(&p, 7, 20.0, 0).unwrap().poll_interval_ms, 100, "5 minutes at 20 ms a minute");
    assert!(floor(&p, &spec(&p, 7, 20.0, 0).unwrap()).is_none(), "a fitted interval is not a finding");

    let min = crate::protocol::MIN_POLL_INTERVAL_MS;
    assert_eq!(spec(&p, 7, 1.0, 0).unwrap().poll_interval_ms, min, "5 real ms is a request storm");
    assert_eq!(spec(&p, 7, f64::NAN, 0).unwrap().poll_interval_ms, min, "a NaN factor asks for nothing");
    let ceiling = crate::protocol::DEFAULT_POLL_INTERVAL_MS;
    assert_eq!(spec(&p, 7, 1e9, 0).unwrap().poll_interval_ms, ceiling, "never slower than it used to be");
}

/// And a run nothing rerouted has no latency on either side, so the difference is
/// unmeasured rather than 0.0 — which would read as "the transport cost nothing".
#[test]
fn discovery_is_unmeasured_when_neither_side_rerouted() {
    let (p, events) = small();
    let quiet = Parameters { fail_rate: 0.0, ..p };
    let measured = super::local(&quiet, &events, 7);
    assert_eq!(measured.avg_reroute_latency(), None, "no failures, no latency");
    assert!(discovery(&quiet, &events, 7, &measured).is_none());
}

/// The host SETS the interval, so an older `facility.json` that never mentioned it must
/// still load — as the 1000 ms the client used to hardcode.
#[test]
fn a_spec_written_before_the_poll_interval_existed_still_loads() {
    let p = Parameters::default();
    let sent = spec(&p, 7, 1.0, 60).unwrap();
    let json = serde_json::to_string(&sent).expect("json");
    let older = json.replace(&format!(r#","poll_interval_ms":{}"#, sent.poll_interval_ms), "");
    assert!(!older.contains("poll_interval_ms"), "the field must be the one removed: {older}");
    let back: FacilitySpec = serde_json::from_str(&older).expect("an older spec still parses");
    assert_eq!(back.poll_interval_ms, crate::protocol::DEFAULT_POLL_INTERVAL_MS);
}

/// S-104a: the policy is part of the deployment, so it has to be on the wire. `write`
/// (`bridge.rs`) stages `facility.json` as exactly this string, so what serializes here is
/// what the guest reads.
#[test]
fn the_staged_spec_carries_the_policy_the_run_was_asked_for() {
    let p = Parameters { scheduler_type: "lottery".to_string(), ..Default::default() };
    let s = spec(&p, 7, 1.0, 60).unwrap();
    assert_eq!(s.scheduler, "lottery", "not the default, the one asked for");
    let staged = serde_json::to_string(&s).expect("json");
    assert!(staged.contains(r#""scheduler":"lottery""#), "{staged}");
}

/// Same reason `poll_interval_ms` has a default: a `facility.json` written before the
/// field existed still loads, with the default rule (fcfs since rebuild slice 1; it was
/// greedy, so such a file now deploys fcfs).
#[test]
fn a_spec_written_before_the_policy_existed_still_loads_with_the_default_rule() {
    let json = serde_json::to_string(&spec(&Parameters::default(), 7, 1.0, 60).unwrap()).expect("json");
    let older = json.replace(r#","scheduler":"fcfs""#, "");
    assert!(!older.contains("scheduler"), "the field must be the one removed: {older}");
    let back: FacilitySpec = serde_json::from_str(&older).expect("an older spec still parses");
    assert_eq!(back.scheduler, crate::parameters::defaults::default_scheduler_type());
}

/// The anti-`from_name` test for the policy: a typo'd `--scheduler` must be refused where
/// the deployment is resolved, not silently become the default rule under `edf`'s name.
#[test]
fn an_unknown_policy_is_refused_by_name_instead_of_becoming_the_default() {
    let p = Parameters { scheduler_type: "edff".to_string(), ..Default::default() };
    let e = policy(&spec(&p, 7, 1.0, 60).unwrap()).map(|_| ()).expect_err("'edff' must not resolve");
    assert!(e.contains("edff"), "{e}");
    assert!(e.contains("edf") && e.contains("random"), "the error must list the valid set: {e}");
    let good = Parameters { scheduler_type: "edf".to_string(), ..Default::default() };
    assert!(policy(&spec(&good, 7, 1.0, 60).unwrap()).is_ok(), "and the real name resolves");
}

/// Stub-bridge tests, split out at S-52b when this file reached its 250-line limit.
/// Unix-only because the stub is a shell script that has to be marked executable; it runs
/// on the Darwin machines simlab is developed on and in CI on Linux (ubuntu-latest,
/// `.github/workflows/ci.yml`). Behaviour-preserving move, plus the new fleet-report
/// assertions.
#[cfg(unix)]
#[path = "stubtests.rs"]
mod stub;

/// Who owns the fleet (S-170), split from `stub` for the same reason `stub` was split from
/// here — the 250-line limit. Unix-only for the same reason too: it drives the same
/// shell-script stubs, and it reaches into `stub` for the two helpers that build them.
#[cfg(unix)]
#[path = "guardtests.rs"]
mod guard;
