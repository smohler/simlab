//! S-157. The barrier, the request path, and what survives a swap; on the event core's
//! interface since rebuild slice 5b (the barrier is the session's `may_admit`, and a drained
//! system commits a pending swap at `on_leave` too).

use super::*;
use crate::demand::DemandEvent;
use crate::engine::core::ExpView;
use crate::graph::Graph;
use crate::parameters::Parameters;
use crate::scheduler::{HoldCtx, from_name};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// A policy that counts the sessions it opened, the seed it was opened with, the joins it was
/// told, and the hold decisions it was asked.
#[derive(Default)]
struct Probe {
    sessions: AtomicUsize,
    /// The seed of the last session, plus one (0 = never opened).
    seeded: AtomicU64,
    joined: Arc<AtomicUsize>,
    held: Arc<AtomicUsize>,
}

impl Scheduler for Probe {
    fn name(&self) -> &'static str {
        "probe"
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        self.sessions.fetch_add(1, Ordering::SeqCst);
        self.seeded.store(init.seed + 1, Ordering::SeqCst);
        Box::new(ProbeSession { joined: Arc::clone(&self.joined), held: Arc::clone(&self.held) })
    }
}

#[derive(Clone)]
struct ProbeSession {
    joined: Arc<AtomicUsize>,
    held: Arc<AtomicUsize>,
}

impl Session for ProbeSession {
    fn hold(&self, _ctx: &HoldCtx) -> bool {
        self.held.fetch_add(1, Ordering::SeqCst);
        true
    }

    fn on_join(&mut self, _exp: &ExpView, _now: f64) {
        self.joined.fetch_add(1, Ordering::SeqCst);
    }
}

/// An `Arc<Probe>` as a `Box<dyn Scheduler>`, so a test keeps the counters the wrapper owns.
struct Held(Arc<Probe>);

impl Scheduler for Held {
    fn name(&self) -> &'static str {
        "probe"
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        self.0.session(init)
    }
}

fn random() -> Switching {
    Switching::new(from_name("random"), "random")
}

/// A run's inputs, for opening a session outside the engine.
struct Week {
    graph: Graph,
    params: Parameters,
    events: Vec<DemandEvent>,
}

impl Week {
    fn new() -> Self {
        let params = Parameters { total_experiments: 4, ..Parameters::default() };
        Self { graph: Graph::build(&params), events: crate::demand::generate(&params, 1), params }
    }

    fn open(&self, policy: &Switching, seed: u64) -> Box<dyn Session> {
        policy.session(&Init { seed, graph: &self.graph, params: &self.params, events: &self.events, now: 0.0 })
    }

    fn view(&self, i: usize) -> ExpView {
        let layout = crate::engine::core::Layout::new(&self.graph);
        let plan = Arc::new(crate::paths::plan::Plan::from_dag(self.events[i].dag.as_deref().unwrap(), &self.graph, &self.params));
        ExpView::new(&self.events[i], plan, None, &layout)
    }
}

fn hold_ctx() -> HoldCtx {
    HoldCtx { now: 0.0, node: 0, next_time_sensitive: false, others_waiting: 0 }
}

/// Puts a policy the registry does not build behind the barrier.
fn pend(policy: &Switching, probe: &Arc<Probe>) {
    *policy.shared.pending.lock().expect("the pending policy") = Some(Ranked { name: "probe".into(), policy: Box::new(Held(Arc::clone(probe))) });
}

#[test]
fn a_name_no_scheduler_answers_to_is_refused_at_the_request() {
    let (policy, week) = (random(), Week::new());
    let session = week.open(&policy, 1);
    assert!(policy.request("edfx").is_err(), "a typo must not fall back in silence");
    assert!(session.may_admit(0), "a refused request leaves no barrier behind");
    assert_eq!(policy.policy(), "random");
}

#[test]
fn asking_for_the_policy_in_force_is_a_no_op() {
    let (policy, week) = (random(), Week::new());
    let session = week.open(&policy, 1);
    policy.request("random").expect("the policy in force resolves");
    assert!(session.may_admit(0));
    assert!(policy.switches().is_empty(), "a watcher re-reading its file must not log a switch");
    assert_eq!(policy.policies(), vec!["random".to_string()]);
}

#[test]
fn the_barrier_refuses_admission_until_the_old_policys_work_has_left() {
    let (policy, week) = (random(), Week::new());
    let session = week.open(&policy, 1);
    policy.request("edf").expect("edf is in the registry");
    assert!(!session.may_admit(3), "three experiments still in the system under random");
    assert!(!session.may_admit(1), "one is still one");
    assert_eq!(policy.policy(), "random", "nothing swaps while anything is in the system");
    assert!(session.may_admit(0), "drained, so the swap commits and admission resumes");
    assert_eq!(policy.policy(), "edf");
}

/// The barrier is consulted only when someone waits, so a drained system must also commit a swap
/// when the last experiment LEAVES: a fleet whose backlog is momentarily empty still switches.
#[test]
fn the_last_experiment_leaving_commits_a_drained_switch() {
    let (policy, week) = (random(), Week::new());
    let mut session = week.open(&policy, 1);
    session.on_join(&week.view(0), 0.0);
    session.on_admit(0, 0.0);
    policy.request("edf").expect("edf is in the registry");
    assert_eq!(policy.policy(), "random");
    session.on_leave(0, 50.0);
    assert_eq!(policy.policy(), "edf", "a switch must not wait for an arrival");
}

#[test]
fn the_switch_log_says_which_policies_and_that_the_run_had_two_segments() {
    let (policy, week) = (random(), Week::new());
    let session = week.open(&policy, 1);
    policy.request("edf").expect("edf is in the registry");
    assert!(session.may_admit(0));
    policy.request("sjf").expect("sjf is in the registry");
    assert!(session.may_admit(0));
    let switches = policy.switches();
    assert_eq!(switches.len(), 2);
    assert_eq!((switches[0].from.as_str(), switches[0].to.as_str()), ("random", "edf"));
    assert_eq!((switches[1].from.as_str(), switches[1].to.as_str()), ("edf", "sjf"));
    assert_eq!(policy.policies(), vec!["random", "edf", "sjf"]);
    assert!(switches[0].after_secs >= 0.0);
}

/// Rebuild slice 1, on the new interface: an incoming policy opens its session on THIS run's seed.
#[test]
fn an_incoming_policy_opens_its_session_on_the_run_seed() {
    let (policy, week, probe) = (random(), Week::new(), Arc::new(Probe::default()));
    let session = week.open(&policy, 42);
    pend(&policy, &probe);
    assert!(session.may_admit(0));
    assert_eq!(probe.sessions.load(Ordering::SeqCst), 1, "the swap opens one fresh session");
    assert_eq!(probe.seeded.load(Ordering::SeqCst), 43, "the incoming session was not opened with seed 42");
}

/// What waits in the backlog at the swap is replayed to the incoming policy, so it ranks work it
/// did not see arrive; what was admitted is not.
#[test]
fn an_incoming_policy_is_told_of_the_backlog() {
    let (policy, week, probe) = (random(), Week::new(), Arc::new(Probe::default()));
    let mut session = week.open(&policy, 1);
    (0..3).for_each(|i| session.on_join(&week.view(i), i as f64));
    session.on_admit(0, 3.0);
    session.on_leave(0, 4.0);
    pend(&policy, &probe);
    assert!(session.may_admit(0));
    assert_eq!(probe.joined.load(Ordering::SeqCst), 2, "experiments 1 and 2 wait; 0 left already");
}

#[test]
fn every_decision_reaches_the_policy_in_force_and_not_the_one_it_replaced() {
    let (policy, week, probe) = (random(), Week::new(), Arc::new(Probe::default()));
    let session = week.open(&policy, 1);
    assert!(!session.hold(&hold_ctx()), "random holds only a time-sensitive step");
    pend(&policy, &probe);
    assert!(session.may_admit(0));
    assert!(session.hold(&hold_ctx()), "the probe holds everything");
    assert_eq!(probe.held.load(Ordering::SeqCst), 1);
}

#[test]
fn the_control_file_reads_a_name_and_treats_blank_and_absent_alike() {
    let dir = std::env::temp_dir().join(format!("s157-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temp directory");
    let path = dir.join("policy");
    assert_eq!(super::read(&path), None, "no file is no request");
    std::fs::write(&path, "  \n").expect("write");
    assert_eq!(super::read(&path), None, "a blank file is no request");
    std::fs::write(&path, " edf \n").expect("write");
    assert_eq!(super::read(&path).as_deref(), Some("edf"), "trimmed, one line");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_watched_file_is_what_switches_a_running_policy() {
    let dir = std::env::temp_dir().join(format!("s157-watch-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temp directory");
    let path = dir.join("policy");
    let week = Week::new();
    let policy = Arc::new(random());
    let session = week.open(&policy, 1);
    policy.watch(path.clone(), std::time::Duration::from_millis(5));
    std::fs::write(&path, "edf").expect("write");
    let switched = (0..200).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(5));
        session.may_admit(0) && policy.policy() == "edf"
    });
    assert!(switched, "the watcher must see a file written after the run started");
    std::fs::remove_dir_all(&dir).ok();
}

/// A whole week on the core with a switch requested before it starts: the first admission
/// commits it, and every experiment still finishes.
#[test]
fn a_switched_run_finishes_every_experiment() {
    let week = Week::new();
    let policy = random();
    policy.request("fcfs").expect("fcfs is in the registry");
    let r = crate::engine::run(&week.graph, &week.params, &week.events, 1, &policy);
    assert_eq!((r.completed, r.total), (week.events.len(), week.events.len()));
    assert_eq!(policy.policies(), vec!["random", "fcfs"]);
}
