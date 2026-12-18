// Rebuild slice 9: the old `MLFQScheduler` (a static sort at admission on the priority NUMBER,
// lowest first, with no demotion and no boost) and its helpers are deleted; the event core runs
// [`Mlfq`] below.

use super::bands::{band, CLASSES};
use super::super::inputs::{Input, Need};
use super::super::shares::Turns;
use crate::engine::core::entry::Map;
use crate::engine::core::{Entry, ExpId, ExpView};
use crate::scheduler::{compose, AdmitCtx, Init, PickCtx, Scheduler, Served, Session};
use rand::RngCore;

/// Minutes of instrument time a job may use at each level before it is demoted: level 0 (top)
/// 30, level 1 60, level 2 (bottom) 120. The bottom level has no queue below it, so its
/// allotment only restarts the count.
const ALLOTMENT: [f64; CLASSES as usize] = [30.0, 60.0, 120.0];

/// Every job is boosted to the top level once per this many simulated minutes (12 hours).
const BOOST: f64 = 720.0;

/// Multi-level feedback queue (Corbato, Merwin-Daggett and Daley, CTSS, 1962), with the five rules
/// of Arpaci-Dusseau and Arpaci-Dusseau, OSTEP ch. 8: (1) a job at a higher level runs before one
/// at a lower level; (2) jobs at one level take turns, round robin with a one-step quantum;
/// (3) a new job enters the top level; (4) a job that has used its allotment at a level is
/// demoted one level; (5) every 720 minutes every job is boosted back to the top. The levels are
/// three, with allotments of 30, 60 and 120 minutes of INSTRUMENT time, charged in the real
/// minutes each step took, once per served entry (a Multi group once), at every instrument. A
/// job is the experiment. The allotment is checked when a step ends, so a running step is never
/// interrupted: a 60-minute step that starts at level 0 finishes, and the job is demoted after it.
///
/// Stated adaptation of rule 3: when an experiment declares a `priority`, it enters the level of
/// its band (8-10 the top level, 4-7 the middle, 0-3 the bottom), so a higher priority starts in
/// a higher queue; with none it enters the top level, as the textbook says, and the run reports
/// how many had none. Storage admits by the same level. Routing is the neutral default (earliest
/// start). State: each live job's level and the minutes used at it, moved only by `on_complete`
/// and the boost timer.
#[derive(Debug, Clone, Copy, Default)]
pub struct Mlfq;

impl Scheduler for Mlfq {
    fn name(&self) -> &'static str {
        "mlfq"
    }

    fn needs(&self) -> &'static [(Input, Need)] {
        &[(Input::Priority, Need::Optional)]
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        Box::new(Levels { next_boost: init.now + BOOST, ..Levels::default() })
    }
}

/// A job's place: its level and the minutes it has used there.
#[derive(Debug, Clone, Copy, Default)]
struct Place {
    level: u8,
    used: f64,
}

#[derive(Clone, Debug, Default)]
struct Levels {
    jobs: Map<ExpId, Place>,
    turns: Turns,
    next_boost: f64,
}

impl Levels {
    /// A job's level: where it stands, or (not yet seen) the level its priority names.
    fn level(&self, v: &ExpView) -> u8 {
        self.jobs.get(&v.id).map_or_else(|| start(v), |p| p.level)
    }
}

/// The level a job enters: the band of its priority, else the top.
fn start(v: &ExpView) -> u8 {
    v.priority.map_or(0, |p| band(Some(p)))
}

impl Session for Levels {
    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        self.turns.pick(ctx.node, ctx.waiting, |e: &Entry| self.level(ctx.exps.get(e.exp)), |_| true)
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        compose::admit_min(ctx, |v: &ExpView, _| f64::from(self.level(v)))
    }

    fn on_join(&mut self, exp: &ExpView, _now: f64) {
        self.jobs.insert(exp.id, Place { level: start(exp), used: 0.0 });
    }

    fn on_complete(&mut self, served: &Served) {
        self.turns.record(served);
        if !served.performed {
            return;
        }
        let Some(p) = self.jobs.get_mut(&served.entry.exp) else { return };
        p.used += served.minutes;
        if p.used >= ALLOTMENT[p.level as usize] {
            p.level = (p.level + 1).min(CLASSES - 1);
            p.used = 0.0;
        }
    }

    fn on_leave(&mut self, exp: ExpId, _now: f64) {
        self.jobs.remove(&exp);
    }

    fn next_timer(&self) -> Option<f64> {
        Some(self.next_boost)
    }

    fn on_timer(&mut self, now: f64) {
        if now < self.next_boost {
            return; // a stale timer from an earlier policy: this session's boost is not due
        }
        self.jobs.values_mut().for_each(|p| *p = Place::default());
        while self.next_boost <= now {
            self.next_boost += BOOST;
        }
    }
}
