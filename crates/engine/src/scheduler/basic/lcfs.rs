// Rebuild slice 6: the old `LCFSScheduler` (a walk-era rule that sent every step to the
// most-booked instrument and ranked admission on arrival time) is deleted; the event core runs
// [`Lcfs`] below.

use crate::engine::core::Entry;
use crate::scheduler::{AdmitCtx, Init, PickCtx, Scheduler, Session};
use rand::RngCore;

/// Last-come first-served, non-preemptive: a stack (Kleinrock 1975, sec. 1.6; Harchol-Balter 2013,
/// ch. 30). When an instrument frees it serves the entry that joined ITS queue most recently, and
/// when storage has room it admits the experiment submitted most recently. Ties (the same instant)
/// go to the newest: the later entry id, the higher experiment id. That is the one place lcfs breaks
/// the FIFO tie-break every other rule keeps, because "the last arrival" is its definition.
///
/// The stack applies at EVERY instrument's queue, the Store included: when the Store frees with
/// several plates waiting to be fetched, it fetches the newest. There is no exception.
///
/// LCFS says nothing about which instrument a job joins, so routing is the stated neutral default
/// (earliest start). A step already running is never interrupted. Stateless.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lcfs;

impl Scheduler for Lcfs {
    fn name(&self) -> &'static str {
        "lcfs"
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(Lcfs)
    }
}

impl Session for Lcfs {
    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        newest(ctx.waiting, |e: &Entry| (e.ready, e.id.0))
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        newest(ctx.backlog, |&id| {
            let v = ctx.exps.get(id);
            (v.submit, v.id as u64)
        })
    }
}

/// The index of the item with the greatest `(time, id)`.
fn newest<T>(items: &[T], key: impl Fn(&T) -> (f64, u64)) -> usize {
    assert!(!items.is_empty(), "a choice among nothing");
    let order = |a: &(f64, u64), b: &(f64, u64)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
    (1..items.len()).fold(0, |best, i| if order(&key(&items[i]), &key(&items[best])).is_gt() { i } else { best })
}

