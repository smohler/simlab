//! The loop (rebuild slice 5a2, ENGINE_PLAN 1.2, 1.5): the core's internal events and the
//! `Devices` port's completions, in simulated time.
//!
//! ```text
//! loop:
//!   h = the next internal event's time (or infinity)
//!   a completion the port can settle by h  -> the clock moves to it; it is applied
//!   else an internal event at h            -> the clock moves to h
//!   else                                   -> done
//!   then the instant runs to a fixpoint:
//!     every completion due by now, then every internal event due (Up, Arrive, Join, Timer, Open),
//!     then admission, then dispatch, again until nothing changes at this instant
//! ```
//!
//! `Devices::next_completion_by(h)` never hands over an answer while an unanswered operation
//! could still settle before it, so the answers arrive in `(departure, ticket)` order under any
//! transport that reports the told duration, and a cloud run settles in the order a local one
//! does. A refusal can come back before its own predicted end; it is answered at the later of its
//! start and the clock, so the clock still only moves forward. Every move is told to the internal
//! heap too (`Events::advance`), so nothing can be pushed behind a completion's instant.
//!
//! The clock's wall budget (`Clock::exhausted`, S-114) stops ARRIVALS and nothing else: what was
//! admitted drains. A session's timer (`next_timer`) is armed at the start and after each firing,
//! and only while work is left, so a periodic timer cannot keep an empty run alive.

use super::events::Kind;
use super::state::{Core, Ground, Setup};
use crate::engine::{Outcome, Results, TimeSensitive};
use crate::paths::Busy;
use crate::scheduler::Scheduler;
use crate::transport::{Clock, Devices, Settled, Ticket};

/// The most passes one instant may take, and the most events one pass may apply
/// (`Core::run_instant`, `Core::apply_due`): far beyond any real instant (a few of each per
/// experiment), yet reached within seconds by one that never settles.
const MAX_PASSES: u64 = 1_000_000;

/// Run `rule` over `setup` on the event core, against `devices` on `clock`. The same `Results`
/// as `engine::run_with_devices` reports, from the same metric code.
pub fn run(setup: &Setup, rule: &dyn Scheduler, devices: &mut dyn Devices, clock: &mut dyn Clock) -> Results {
    let mut core = Core::new(setup, rule, devices, clock);
    core.start();
    let ran = drive_all(core);
    report(setup.ground(), rule, devices.calendar(), ran)
}

/// The `Results` of a run driven to its end: a whole run's, or a snapshot's continuation's.
pub(super) fn report(run: Ground, rule: &dyn Scheduler, calendar: &Busy, ran: (Vec<Outcome>, Tally)) -> Results {
    let (every, Tally { late, abandoned, windows: (expired, by_step), breakdowns, operators, arrivals, cancelled, fills, carriers, plan }) = ran;
    // The warm-up (issue #33): what was submitted before it ran and is in the timetable
    // (`experiments`), but no figure counts it.
    let outcomes: Vec<Outcome> = every.iter().filter(|o| o.requested >= run.params.warmup).cloned().collect();
    let events = super::derived::as_run(run.events, &arrivals);
    let deadlines = crate::engine::Deadlines::of(&events, &outcomes);
    let by_experiment = crate::engine::byexperiment::of(&events, &outcomes);
    let mut results = super::super::runner::results(outcomes, (run.graph, run.params, &events), rule, calendar.watermarks());
    (results.cancelled, results.warmup, results.batch_fill) = (cancelled, run.params.warmup, fills);
    if run.params.warmup > 0.0 {
        results.experiments = every;
    }
    (results.time_sensitive, results.abandoned, results.deadlines) = (late, abandoned, deadlines);
    (results.expired, results.by_step, results.breakdowns, results.operators) = (expired, by_step, breakdowns, operators);
    (results.by_experiment, results.carriers, results.makespan, results.plan) = (by_experiment, carriers.map(|c| c.counted(results.completed)), makespan(run, &results), plan);
    results
}

/// A generated batch's last result counted, in minutes after the batch was submitted: `sim_span`
/// is the latest finish of the counted experiments. An experiment file keeps its own submit
/// times, so a run of one has none.
fn makespan(run: Ground, r: &Results) -> Option<f64> {
    let generated = !run.events.iter().any(|e| e.from_file);
    run.params.day_batch.filter(|_| generated && r.completed > 0).map(|at| r.sim_span - at)
}

/// What a run counts besides its outcomes: the time-sensitive steps, the plate-visits given up
/// on, the windows' report (expired, by step) and the breakdowns.
pub(super) struct Tally {
    late: TimeSensitive,
    abandoned: usize,
    windows: (usize, Vec<crate::engine::StepResult>),
    breakdowns: Vec<crate::engine::Breakdown>,
    operators: Option<crate::engine::OperatorUse>,
    arrivals: super::entry::Map<usize, f64>,
    cancelled: usize,
    fills: Vec<crate::engine::BatchFill>,
    carriers: Option<crate::engine::Carriers>,
    plan: Option<crate::engine::DayPlan>,
}

/// Drive `core` to the end of its run: the finished experiments, and what the run counted
/// ([`Tally`]). A whole run's core, or a snapshot's continuation's (`snapshot`).
pub(super) fn drive_all(mut core: Core) -> (Vec<Outcome>, Tally) {
    #[cfg(all(feature = "profiling", not(target_arch = "wasm32")))]
    let started = std::time::Instant::now();
    while let Some(t) = core.next_instant() {
        core.run_instant(t);
        #[cfg(all(feature = "profiling", not(target_arch = "wasm32")))]
        crate::engine::profiling::ENGINE_INSTANTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    #[cfg(all(feature = "profiling", not(target_arch = "wasm32")))]
    crate::engine::profiling::ENGINE_CORE_NS.fetch_add(started.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
    let windows = std::mem::take(&mut core.windows).report();
    let operators = core.crew_report(core.now);
    let (arrivals, cancelled) = (std::mem::take(&mut core.derived.arrived), core.derived.cancelled);
    let (fills, carriers) = (core.fills.report(core.graph), core.carry_report());
    let tally = Tally { late: core.late, abandoned: core.abandoned, windows, breakdowns: std::mem::take(&mut core.breakdowns.list), operators, arrivals, cancelled, fills, carriers, plan: core.session.day_plan() };
    (core.finish(), tally)
}

impl Core<'_> {
    pub(super) fn start(&mut self) {
        let own = |e: &&&crate::demand::DemandEvent| e.dag.as_ref().is_none_or(|d| d.spawned.is_none());
        let mut arrivals: Vec<(f64, usize)> = self.demand.values().filter(own).map(|e| (e.time, e.experiment_id)).collect();
        arrivals.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        arrivals.into_iter().for_each(|(t, id)| self.events.push(t, Kind::Arrive(id)));
        self.schedule_breakdowns();
        self.arm_timer();
    }

    /// Move to the next instant, applying the completion that set it, if one did.
    fn next_instant(&mut self) -> Option<f64> {
        self.next_instant_by(f64::INFINITY)
    }

    /// The same, but only to an instant at or before `stop` (where a snapshot is taken,
    /// `snapshot`): `None` leaves every later completion and event where it is.
    pub(super) fn next_instant_by(&mut self, stop: f64) -> Option<f64> {
        if !self.work_left() {
            return None;
        }
        let horizon = self.events.peek_time().unwrap_or(f64::INFINITY);
        if let Some((ticket, settled)) = self.devices.next_completion_by(horizon.min(stop)) {
            self.settle(ticket, settled);
            return Some(self.now);
        }
        (horizon.is_finite() && horizon <= stop).then(|| self.advance(horizon))
    }

    /// Every pass of the instant `t`, until nothing happens. An instant that never settles is a
    /// bug that would otherwise spin forever without a word (a job sent back and forth at no
    /// transit, say): past `MAX_PASSES` passes it panics, naming the instant.
    pub(super) fn run_instant(&mut self, t: f64) {
        let mut passes = 0u64;
        while self.step(t) {
            passes += 1;
            assert!(passes < MAX_PASSES, "the instant {t} has not settled after {MAX_PASSES} passes: the run would never end");
        }
    }

    /// One pass of the instant `t`. True if anything happened.
    pub(super) fn step(&mut self, t: f64) -> bool {
        let mut moved = false;
        while let Some((ticket, settled)) = self.devices.next_completion_by(t) {
            self.settle(ticket, settled);
            moved = true;
        }
        moved |= self.apply_due(t);
        let admitted = self.admit_all();
        let dispatched = self.dispatch_all();
        let freed = self.carry.on && self.settle_doors();
        self.arm_timer();
        dispatched || admitted || moved || freed
    }

    /// Every internal event due by `t`, in order (an event may push another at `t`). True if any
    /// was. Past `MAX_PASSES` events in one pass it panics, as `run_instant` does.
    fn apply_due(&mut self, t: f64) -> bool {
        let mut applied = 0u64;
        while let Some(event) = self.events.pop_due(t) {
            self.apply(event.kind);
            applied += 1;
            assert!(applied < MAX_PASSES, "the instant {t} has applied {MAX_PASSES} events in one pass: the run would never end");
        }
        applied > 0
    }

    /// An answer from the port: the clock moves to it, then it is applied.
    fn settle(&mut self, ticket: Ticket, settled: Settled) {
        let (node, start) = self.service.remove(&ticket).unwrap_or_else(|| panic!("an answer for {ticket:?}, never issued"));
        let _refuser = self.devices.refused();
        match settled {
            Settled::Done(c) => {
                self.advance(c.departure);
                self.done(node, start, c);
            }
            Settled::Refused(_) => {
                self.advance(start);
                self.refused(node, start);
            }
        }
    }

    fn apply(&mut self, kind: Kind) {
        match kind {
            Kind::Replan => self.replan(),
            Kind::Up(node) => self.repaired(node),
            Kind::Breakdown(node) => self.breakdown(node),
            Kind::Unloaded(node) => self.unloaded(node),
            Kind::Crew(true) => self.operator_free(),
            Kind::Crew(false) => self.crew_wake(),
            Kind::Arrive(exp) => self.arrive(exp),
            Kind::Join { job, node, minutes } => _ = self.arrive_at(job, node, minutes),
            Kind::Deliver { .. } | Kind::Carriers | Kind::Pickup { .. } | Kind::Shelved(_) => self.carry_event(kind),
            Kind::Release(exp) => self.release_due(exp),
            Kind::Expire(key) => self.expire(key),
            Kind::Timer => self.timer(),
            Kind::Open(node) => self.servers.touch(node),
        }
    }

    /// The session's timer fired: it hears of it, and the next is armed.
    fn timer(&mut self) {
        self.session.on_timer(self.now);
        self.arm_timer();
    }

    /// `exp` was submitted: it joins the backlog, unless the wall budget is spent.
    fn arrive(&mut self, exp: usize) {
        self.to_arrive -= 1;
        if self.clock.exhausted() {
            return;
        }
        self.session.on_join(self.exps.get(exp), self.now);
        self.gate.arrive(exp);
    }

    pub(super) fn arm_timer(&mut self) {
        let Some(t) = self.session.next_timer().filter(|&t| t > self.now && t != self.armed) else { return };
        if self.work_left() {
            self.armed = t;
            self.events.push(t, Kind::Timer);
        }
    }

    /// The clock moves to `t` (never back).
    fn advance(&mut self, t: f64) -> f64 {
        self.now = self.now.max(t);
        self.clock.advance_to(self.now);
        self.events.advance(self.now);
        self.now
    }

    /// The run is over: everything admitted must have finished.
    fn finish(self) -> Vec<Outcome> {
        assert!(self.service.is_empty(), "{} operations still on the port and none answers", self.service.len());
        let open = self.record.open_count() + self.gate.backlog().len();
        assert_eq!(open, 0, "the run ended with {open} experiments unfinished");
        self.record.outcomes()
    }
}
