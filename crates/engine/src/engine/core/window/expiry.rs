//! EXPIRY (issue #23): perishable work. A step that declares `expires` must START within that
//! many minutes of its anchor (its scheduled release, else the instant it became ready,
//! `paths::window`); otherwise it is SKIPPED: taken out of whatever queue holds it, never
//! served, counted in `Results.expired`, and its plan moves on as if it were done, so a missed
//! day does not hold up the next one and the work behind it does not grow without bound. A
//! step that depends on a skipped one is still released (the plate still needs feeding when its
//! image was missed); a file that wants otherwise says so with its own `expires`.
//!
//! Each released job of such a step is watched from its release to its start (`Windows`): a
//! `Kind::Expire` at its expiry finds it still watched, looks for it in the queues of the
//! instruments that may serve it, and skips it there. One still travelling (to a queue, or
//! through a Q3 park) is skipped when it joins. A job that has started is never interrupted.

use super::super::entry::{Entry, ExpId, Job, NodeId, Visit};
use super::super::events::Kind;
use super::super::state::Core;
use super::Windows;
use crate::engine::bystep::Opened;

/// A watched job: its experiment, step and plate (`None`: a Multi group).
pub type Watch = (ExpId, u16, Option<u16>);

fn watch_of(job: &Job) -> Watch {
    (job.exp, job.step, job.plate)
}

impl Windows {
    /// The job's step is served from `t` (or given up on): no longer watched. A storage visit of
    /// the same plate on its way (a Q3 park) is not its start.
    pub(in super::super) fn started(&mut self, entry: &Entry, t: f64) {
        if matches!(entry.visit, Visit::Process | Visit::Measure) {
            let key = (entry.exp, entry.step, entry.plate);
            self.watched.remove(&key);
            self.steps.started(&key, entry.plates.into(), t);
        }
    }

    /// The job's step finished at `t`.
    pub(in super::super) fn finished(&mut self, entry: &Entry, t: f64) {
        if matches!(entry.visit, Visit::Process | Visit::Measure) {
            self.steps.finished(&(entry.exp, entry.step, entry.plate), entry.plates.into(), t);
        }
    }

    /// Was this job skipped while it travelled? Forgets it either way.
    fn skipped_in_transit(&mut self, job: &Job) -> bool {
        self.in_transit.remove(&watch_of(job)).is_some()
    }
}

impl Core<'_> {
    /// `job`, just released at `ready`, expires at its step's expiry if it declares one. A job
    /// already past its expiry (released late) is skipped at once: false, and nothing goes on.
    pub(in super::super) fn watch(&mut self, job: Job, ready: f64) -> bool {
        let submit = self.submitted_at(job.exp);
        let plan = self.exps.plan(job.exp);
        let step = &plan.steps[job.step as usize];
        let counted = submit >= self.params.warmup;
        if let (Some(name), true) = (&step.window.name, counted) {
            let opened = Opened { anchor: step.window.anchor(submit, ready), ready, max_wait: step.max_wait, due: step.window.due };
            self.windows.steps.released(watch_of(&job), name, job.plates.into(), opened);
        }
        let Some(at) = step.window.expiry(submit, ready) else { return true };
        if at <= self.now {
            self.skip(job, job.from);
            return false;
        }
        self.windows.watched.insert(watch_of(&job), ());
        self.events.push(at, Kind::Expire(watch_of(&job)));
        true
    }

    /// A [`Kind::Expire`]: the job, if not started, is skipped where it waits.
    pub(in super::super) fn expire(&mut self, key: Watch) {
        if self.windows.watched.remove(&key).is_none() {
                return;
        }
        match self.waiting_entry(key) {
            Some((node, i)) => {
                let entry = self.servers.list[node].take(i);
                self.session.on_withdraw(&entry, node, self.now);
                self.skip(entry.job(), node);
            }
            None => {
                self.windows.in_transit.insert(key, ());
            }
        }
    }

    /// A job reaching `node`'s queue: true if it expired on the way, and is skipped here.
    pub(in super::super) fn expired_on_arrival(&mut self, job: Job, node: NodeId) -> bool {
        if job.visit.pinned() || !self.windows.skipped_in_transit(&job) {
            return false;
        }
        self.skip(job, node);
        true
    }

    /// Where the watched job waits: the instrument and its index in that queue.
    fn waiting_entry(&self, (exp, step, plate): Watch) -> Option<(NodeId, usize)> {
        let class = self.exps.plan(exp).steps[step as usize].class;
        let is = |e: &Entry| e.exp == exp && e.step == step && e.plate == plate && matches!(e.visit, Visit::Process | Visit::Measure);
        self.layout.class(class).iter().find_map(|&n| self.servers.list[n].queue.iter().position(is).map(|i| (n, i)))
    }

    /// `job` is skipped at `node`: counted, not recorded as a visit, and its plan moves on.
    fn skip(&mut self, job: Job, node: NodeId) {
        let counted = self.submitted_at(job.exp) >= self.params.warmup;
        self.windows.expired += usize::from(job.plates) * usize::from(counted);
        self.windows.steps.dropped(&watch_of(&job), job.plates.into(), true);
        if job.visit == Visit::Process {
            self.step_performed(job.exp, job.step, job.plates, false);
        }
        let entry = job.enter(self.ids.issue(), self.now, 0.0);
        self.advance_plan(entry, node, self.now);
    }
}
