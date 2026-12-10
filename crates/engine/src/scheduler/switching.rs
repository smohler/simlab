//! S-157: the policy a RUNNING fleet ranks with, swapped mid-run at a drain barrier.
//!
//! A [`Scheduler`] that holds another one and delegates every decision to the session it opened,
//! so nothing in the engine or the transport knows a policy can change. Rebuild slice 5b moved it
//! onto the event core's interface (ENGINE_PLAN 2.5): its session holds the CURRENT policy's
//! session, and the request lives in state shared with the watcher thread.
//!
//! **THE ANSWER IS DRAIN**, of the three the ticket names (drain / split / recall):
//!
//! * `recall` needs a cancel path this fleet does not have, and building one would BE the
//!   double-execution hazard: `poll_task` REMOVES a task, so a host cannot tell a task still
//!   waiting from one already running on a device.
//! * `split` keeps the pipeline full but leaves a window in which both policies hold
//!   instruments. Each TASK stays attributable — it carries its policy — but a resource-centric
//!   metric does not: occupancy merges intervals per instrument over a span, and in that window
//!   the span belongs to two policies. `dist_balance` is tested through that metric.
//! * `drain` holds admission until the outgoing policy's work has finished, then swaps. It costs
//!   one pipeline depth of real idle per switch, and buys a run that is two segments each
//!   attributable to ONE policy. Nothing is cancelled and nothing re-posted.
//!
//! The barrier is [`Session::may_admit`], asked by the gate before every admission with the
//! number of experiments admitted and unfinished; the swap commits there when that number is 0,
//! or when the last of them leaves (`on_leave`), so an empty backlog cannot hold a drained switch
//! back. An experiment is the unit, not an operation: swapping under a running one would split
//! one experiment's routing across two policies.
//!
//! **The swap.** The incoming policy opens a FRESH session on the run's own `Init` (seed, lab,
//! parameters, week: kept by this session for the purpose), and is told `on_join` for every
//! experiment still in the backlog, at its own arrival time, so it ranks the waiting work as if it
//! had seen it arrive. `may_admit` takes `&self`, so the commit goes through a `RefCell`: the one
//! place a decision changes state, because the barrier IS the commit point.

use super::session::{Init, Scheduler, Session};
use super::try_from_name;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

/// One committed switch: the policies either side of it, and how far into the run it fell in real
/// seconds. The per-task record is the stamps' `policy` column; this is the run-level one.
#[derive(Debug, Clone, PartialEq)]
pub struct Switch {
    pub from: String,
    pub to: String,
    pub after_secs: f64,
}

/// A named policy: the rule, and the registry name the stamps carry.
pub(super) struct Ranked {
    pub(super) name: String,
    pub(super) policy: Box<dyn Scheduler>,
}

/// What the watcher thread, the run's session and the reports share.
pub(super) struct Shared {
    current: RwLock<Ranked>,
    /// A resolved policy waiting for the system to drain. `Some` IS the barrier.
    pub(super) pending: Mutex<Option<Ranked>>,
    switches: RwLock<Vec<Switch>>,
    origin: Instant,
}

/// The policy in force, plus the one requested and not yet in force.
pub struct Switching {
    shared: Arc<Shared>,
    /// The deployed policy's name: what `Scheduler::name` (and so `Results.inputs`) reports.
    first: &'static str,
}

impl Switching {
    pub fn new(policy: Box<dyn Scheduler>, name: &str) -> Self {
        let first = policy.name();
        let current = RwLock::new(Ranked { name: name.to_string(), policy });
        let shared = Shared { current, pending: Mutex::new(None), switches: RwLock::new(Vec::new()), origin: Instant::now() };
        Self { shared: Arc::new(shared), first }
    }

    /// The policy ordering tasks right now, by its registry name. Read per submission, so a task's
    /// stamp says who ranked it rather than who was deployed.
    pub fn policy(&self) -> String {
        self.shared.policy()
    }

    /// Every switch this run committed, in order. Empty for a run nobody switched.
    pub fn switches(&self) -> Vec<Switch> {
        self.shared.switches.read().expect("the switch log").clone()
    }

    /// The policies that ranked this run, in order: one name for an unswitched run.
    pub fn policies(&self) -> Vec<String> {
        let switches = self.switches();
        let first = switches.first().map(|s| s.from.clone()).unwrap_or_else(|| self.policy());
        std::iter::once(first).chain(switches.into_iter().map(|s| s.to)).collect()
    }

    /// Ask for `name` to take over. Resolved HERE, through the registry the deploy used, so a
    /// name no scheduler answers to is refused at the request rather than falling back to the
    /// default rule in silence at the swap. Asking for the policy in force is a no-op, which is
    /// what lets a watcher re-read its file every poll without requesting a swap per read.
    pub fn request(&self, name: &str) -> Result<(), String> {
        if name == self.policy() {
            return Ok(());
        }
        let policy = try_from_name(name)?;
        *self.shared.pending.lock().expect("the pending policy") = Some(Ranked { name: name.to_string(), policy });
        Ok(())
    }

    /// Poll `path` for a policy name until this policy is dropped (S-157). One line, a registry
    /// name; trimmed, and an empty or unreadable file is no request. A thread rather than a read
    /// inside `may_admit`, because the request has to be able to arrive while the engine is
    /// blocked on the wire. `Weak`, so the run's own `Arc` is what ends the watch.
    pub fn watch(self: &Arc<Self>, path: PathBuf, every: Duration) {
        let watched = Arc::downgrade(self);
        std::thread::spawn(move || {
            while let Some(policy) = watched.upgrade() {
                if let Some(name) = read(&path) {
                    let _ = policy.request(&name);
                }
                drop(policy);
                std::thread::sleep(every);
            }
        });
    }
}

impl Shared {
    fn policy(&self) -> String {
        self.current.read().expect("the policy lock").name.clone()
    }

    /// The pending policy, if one is waiting, now in force; the switch is logged.
    pub(super) fn commit(&self) -> Option<std::sync::RwLockReadGuard<'_, Ranked>> {
        let incoming = self.pending.lock().expect("the pending policy").take()?;
        let mut current = self.current.write().expect("the policy lock");
        let after_secs = self.origin.elapsed().as_secs_f64();
        self.switches.write().expect("the switch log").push(Switch { from: current.name.clone(), to: incoming.name.clone(), after_secs });
        *current = incoming;
        drop(current);
        Some(self.current.read().expect("the policy lock"))
    }
}

/// The requested name, or `None` for a file that is absent, empty or unreadable.
fn read(path: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let name = text.trim();
    (!name.is_empty()).then(|| name.to_string())
}

impl Scheduler for Switching {
    fn name(&self) -> &'static str {
        self.first
    }

    /// The deployed policy's inputs, which is what `Results.inputs` reports for the run.
    fn needs(&self) -> &'static [(super::inputs::Input, super::inputs::Need)] {
        self.shared.current.read().expect("the policy lock").policy.needs()
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        let current = self.shared.current.read().expect("the policy lock").policy.session(init);
        let run = Run { seed: init.seed, graph: init.graph.clone(), params: init.params.clone(), events: init.events.to_vec() };
        Box::new(Live::new(Arc::clone(&self.shared), RefCell::new(current), run))
    }
}

#[path = "switchlive.rs"]
mod live;
use live::{Live, Run};

#[cfg(test)]
#[path = "switchingtests.rs"]
mod tests;
