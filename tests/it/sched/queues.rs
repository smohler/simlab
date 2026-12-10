//! The queue rules' mechanisms (rebuild slice 9) that the textbook scenarios cannot reach: mlfq's
//! boost (rule 5 of OSTEP ch. 8) and multilevel's declared class over the priority band.
//! One incubator (`textbook::share::LAB`), storage out of the way.

use crate::harness::{chain, file, run_with};

const LAB: &str = r#"
[lab]
name = "one incubator"
[transit]
within_bench = 0.5
between_benches = 0.5
[[bench]]
name = "Only"
instruments = [
  { name = "Hotel",  capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Inc",    capacity = "single", duration = "long",  processing_time = 10.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// **Property (OSTEP rule 5):** every 720 minutes every job returns to the top queue, so a long
/// job that short newcomers have starved since its demotion gets the instrument again.
///
/// **Scenario:** J (id 0) is two 60-minute incubations. Sixty 20-minute jobs arrive every 15
/// minutes from t=0, more work than `Inc` can do, so a short job is always waiting at level 0
/// and J (demoted after its first step) is never served. The boost at 720 puts J back at level
/// 0, where its step has waited longest, so it takes the next free slot after 720.
///
/// Without the boost J's second step waits until the shorts run out (about t=1200).
#[test]
fn the_boost_returns_a_starved_job_to_the_top_queue() {
    let mut exps = vec![chain(0.0, &[("incubate", 60.0), ("incubate", 60.0)])];
    exps.extend((0..60).map(|k| chain(15.0 * f64::from(k) + 1.0, &[("incubate", 20.0)])));
    let r = run_with("mlfq", LAB, &file(exps), 42, |p, _| p.storage_capacity = 1000);
    let second = r.at("Inc").into_iter().filter(|v| v.experiment_id == 0).nth(1).expect("J's second incubation").start;
    assert!((720.0..750.0).contains(&second), "J's second step should start right after the boost at 720, started {second}");
}

/// **Property (Silberschatz 5.3.5):** a declared class is the experiment's class whatever its
/// priority says; the priority band is only the fallback.
///
/// **Scenario:** E0 declares class 2 with priority 10 (band: the top queue); E1 declares class 0
/// with priority 1 (band: the bottom). Both reach the Store at 0. By class E1 is served first at
/// every instrument; by band E0 would be.
#[test]
fn a_declared_class_beats_the_priority_band() {
    let exps = vec![chain(0.0, &[("incubate", 60.0)]), chain(0.0, &[("incubate", 60.0)])];
    let r = run_with("multilevel", LAB, &file(exps), 42, |p, ev| {
        p.storage_capacity = 1000;
        (ev[0].class, ev[0].priority, ev[1].class, ev[1].priority) = (Some(2), Some(10), Some(0), Some(1));
    });
    assert_eq!(r.order_at("Inc")[0], 1, "class 0 goes first although its priority is 1");
}

/// **Property (OSTEP rule 5, under the live switch):** a policy switched INTO mlfq boosts on its
/// own clock, 720 minutes after it opened, exactly as a deployed mlfq does.
///
/// **Scenario:** the boost scenario above, deployed as fcfs with mlfq requested at t=0, so the
/// swap commits at the first admission. J's second step must start right after 720, not wait
/// for the shorts to run out.
#[test]
fn a_policy_switched_into_mlfq_still_boosts() {
    use simlab::{engine, parameters::Parameters, protocol, scheduler};
    let mut exps = vec![chain(0.0, &[("incubate", 60.0), ("incubate", 60.0)])];
    exps.extend((0..60).map(|k| chain(15.0 * f64::from(k) + 1.0, &[("incubate", 20.0)])));
    let mut p = Parameters::default();
    let manifest = lab_manifest::parse(LAB).unwrap();
    let (graph, events) = protocol::scenario(&mut p, &file(exps), Some(&manifest), 42).unwrap();
    p.storage_capacity = 1000;
    let policy = scheduler::Switching::new(scheduler::from_name("fcfs"), "fcfs");
    policy.request("mlfq").unwrap();
    let r = engine::run(&graph, &p, &events, 42, &policy);
    let rows = simlab::report::schedule::rows(&r, &graph);
    let mut starts: Vec<f64> = rows.iter().filter(|r| r.experiment_id == 0 && r.instrument.as_deref() == Some("Inc")).map(|r| r.start).collect();
    starts.sort_by(f64::total_cmp);
    assert!((720.0..750.0).contains(&starts[1]), "J's second step should start right after the boost at 720, started {}", starts[1]);
}

/// **Property (OSTEP rule 5, clock of the switch):** the boost timer of a policy switched INTO
/// mlfq starts at the instant the swap commits (`Init.now`), not at t=0.
///
/// **Scenario:** the boost scenario shifted by 500 minutes: J is submitted at 500 and the shorts
/// every 15 minutes from 501, deployed as fcfs with mlfq requested. The swap commits at the first
/// admission, 500, so the boost lands at 1220 and J's second step starts right after it. A timer
/// that ignored `now` would boost at 720 (nothing to boost) and next at 1440.
#[test]
fn a_policy_switched_into_mlfq_late_boosts_720_after_the_commit() {
    use simlab::{engine, parameters::Parameters, protocol, scheduler};
    let mut exps = vec![chain(500.0, &[("incubate", 60.0), ("incubate", 60.0)])];
    exps.extend((0..60).map(|k| chain(15.0 * f64::from(k) + 501.0, &[("incubate", 20.0)])));
    let mut p = Parameters::default();
    let manifest = lab_manifest::parse(LAB).unwrap();
    let (graph, events) = protocol::scenario(&mut p, &file(exps), Some(&manifest), 42).unwrap();
    p.storage_capacity = 1000;
    let policy = scheduler::Switching::new(scheduler::from_name("fcfs"), "fcfs");
    policy.request("mlfq").unwrap();
    let r = engine::run(&graph, &p, &events, 42, &policy);
    let rows = simlab::report::schedule::rows(&r, &graph);
    let mut starts: Vec<f64> = rows.iter().filter(|r| r.experiment_id == 0 && r.instrument.as_deref() == Some("Inc")).map(|r| r.start).collect();
    starts.sort_by(f64::total_cmp);
    assert!((1220.0..1250.0).contains(&starts[1]), "J's second step should start right after the boost at 1220, started {}", starts[1]);
}
