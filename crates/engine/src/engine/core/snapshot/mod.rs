//! A SNAPSHOT of a run (issue #79): its whole state at an instant, continued as a separate run
//! while the run itself, or another continuation, goes on unaffected.
//!
//! **What it keeps.** Everything a continuation reads: the event heap, every server with its
//! queue, the storage slots and the admission gate, each experiment's live view, plan progress and
//! record, the plates parked and the steps released, the windows, the breakdowns, the preparations,
//! the operators, the batch runs, the copies of each zone, the carriers (units, moves waiting,
//! plates held and blocked), every random stream (the rule's, each experiment's failure stream,
//! each instrument's breakdown and repair stream) and the transport's calendar and answers still
//! due (`transport::Reservations`). The facility, the parameters and the week are borrowed, not
//! copied. `Core::fork` names every field of the core, so a new one cannot be left out.
//!
//! **The rule.** Every session is `Clone` (`scheduler::Fork`, which the compiler enforces), so
//! [`Snapshot::resume`] carries on with a copy of the rule's state: a seeded run snapshot at any
//! instant and resumed under the same rule and parameters reports exactly the `Results` the run
//! itself does. [`Snapshot::resume_under`] carries on under ANOTHER rule: its session opens at the
//! instant (`Init.now`) and is told what is under way as the hooks it would have heard
//! (`replay.rs` says which); the rule's own random stream goes on from where the run's was.
//!
//! **Failures off** ([`Continue::failures`]): no service fails and no instrument breaks down from
//! the instant on; what is down at the instant stays down until its repair.
//!
//! **Only in process.** A snapshot copies the transport, which only `Local` can do
//! (`Devices::reservations`); a continuation runs on the virtual clock.

mod fork;
mod replay;
mod replan;

use super::port::{drive_all, report};
use super::state::{Core, Ground, Setup};
use crate::engine::Results;
use crate::parameters::Parameters;
use crate::paths::Busy;
use crate::scheduler::{Init, Scheduler, Session};
use crate::transport::{Clock, Devices, Local, Reservations, Virtual};
use fork::Detached;

/// A run's state at an instant: see the module header.
pub struct Snapshot<'a> {
    /// The run's core, copied, on a port that never runs it.
    core: Core<'a>,
    port: Reservations,
    /// The rule the run was under.
    rule: &'static str,
}

/// How a snapshot is continued.
#[derive(Clone, Copy)]
pub struct Continue<'p> {
    /// The parameters it continues under, read wherever the run reads them from the instant on.
    /// What a run sets up from them at its start (storage slots, staffed hours) is the snapshot's.
    pub params: &'p Parameters,
    /// False: no service fails and no instrument breaks down from the instant on.
    pub failures: bool,
}

/// Run `rule` over `setup` until every instant up to `at` has run, and take a snapshot there.
pub fn snapshot_at<'a>(setup: &Setup<'a>, rule: &dyn Scheduler, at: f64) -> Snapshot<'a> {
    let mut busy = Busy::new(setup.graph.nodes.len());
    let (mut devices, mut clock) = (Local::new(&mut busy), Virtual::default());
    let mut core = Core::new(setup, rule, &mut devices, &mut clock);
    core.start();
    while let Some(t) = core.next_instant_by(at) {
        core.run_instant(t);
    }
    core.snapshot(setup.ground(), rule.name()).expect("the in-process transport can be copied")
}

impl Core<'_> {
    /// This run's state now, on `ground`; `None` on a transport that cannot be copied.
    pub(super) fn snapshot<'b>(&self, ground: Ground<'b>, rule: &'static str) -> Option<Snapshot<'b>> {
        let port = self.devices.reservations()?;
        Some(Snapshot { core: self.fork(ground, Detached::port(), self.session.fork()), port, rule })
    }
}

impl Snapshot<'_> {
    /// The instant: the last one the run had reached.
    pub fn now(&self) -> f64 {
        self.core.now
    }

    /// The name of the rule the run was under.
    pub fn rule(&self) -> &'static str {
        self.rule
    }

    /// Continue under the run's own rule (`rule` must be it), with a copy of its session.
    pub fn resume(&self, rule: &dyn Scheduler, how: Continue) -> Results {
        assert_eq!(rule.name(), self.rule, "a snapshot resumes under the rule it was taken under; resume_under opens another");
        self.go(rule, how, None)
    }

    /// Continue under `rule`, whose session opens at the instant (`Init.now`) and hears what is
    /// under way: `on_join` for every experiment that arrived and has not left, `on_admit` for
    /// every admitted one, then instrument by instrument `on_enqueue` and `on_start` for what is in
    /// service and `on_enqueue` for its queue. Nothing of the past, and the run's timer is dropped.
    pub fn resume_under(&self, rule: &dyn Scheduler, how: Continue) -> Results {
        self.go(rule, how, Some(rule))
    }

    /// The continuation: a copy of the core on a transport of its own, run to the end.
    fn go(&self, rule: &dyn Scheduler, how: Continue, opens: Option<&dyn Scheduler>) -> Results {
        let calm = (!how.failures).then(|| crate::scheduler::planned::failure_free(self.core.graph, how.params));
        let (graph, params) = calm.as_ref().map_or((self.core.graph, how.params), |(g, p)| (g, p));
        let ground = Ground { graph, params, events: self.core.week };
        let (mut port, mut clock) = (self.port.clone(), Virtual::default());
        clock.advance_to(self.core.now);
        let mut devices = port.local();
        let mut core = self.core.fork(ground, (&mut devices, &mut clock), self.session(ground, opens));
        if !how.failures {
            core.calm();
        }
        if opens.is_some() {
            core.opened();
        }
        let ran = drive_all(core);
        report(ground, rule, devices.calendar(), ran)
    }

    /// A copy of the run's session, or `opens`'s opened at the instant.
    fn session(&self, ground: Ground, opens: Option<&dyn Scheduler>) -> Box<dyn Session> {
        let Some(rule) = opens else { return self.core.session.fork() };
        let init = Init { seed: self.core.seed, graph: ground.graph, params: ground.params, events: ground.events, now: self.core.now };
        rule.session(&init)
    }
}
