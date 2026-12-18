//! Admission picks through the gate, as the engine will wire them: the gate's pick closure
//! builds an `AdmitCtx` over the gate's own backlog and asks the session. FIFO by submission is
//! the default and every keyed admission's tie-break.

use super::experiments;
use crate::engine::core::{Asks, ExpId, Experiments, Gate, Layout, Slots};
use crate::graph::Graph;
use crate::parameters::Parameters;
use crate::scheduler::compose;
use crate::scheduler::keyed::{Dir, Keyed};
use crate::scheduler::rng::sched_rng;
use crate::scheduler::{Init, Scheduler, Session};
use crate::scheduler::AdmitCtx;

/// Submitted at 0, 0, 3, 5 with `minutes` of work each, arriving in that order.
fn backlog(minutes: &[f64]) -> (Gate, Experiments) {
    let layout = Layout::new(&Graph::simple(&Parameters::default()));
    let mut gate = Gate::default();
    (0..4).for_each(|e| gate.arrive(e));
    (gate, experiments(&[0.0, 0.0, 3.0, 5.0], minutes, &layout))
}

/// Who `session` admits first from the backlog.
fn first(session: &dyn Session, minutes: &[f64]) -> ExpId {
    let (mut gate, exps) = backlog(minutes);
    let slots = Slots::new(vec![0], 8);
    let mut rng = sched_rng(0);
    let mut pick = |backlog: &[ExpId], free_slots: usize| session.admit(&AdmitCtx { now: 6.0, backlog, free_slots, exps: &exps }, &mut rng);
    gate.next(&slots, &mut Asks { plates: &|_| 1, pick: &mut pick, may: &|_| true, room: &|_| usize::MAX }).expect("room for one").exp
}

fn keyed(dir: Dir) -> Box<dyn Session> {
    let total = |_: &_, x: &crate::engine::core::ExpView, _: f64| x.work_total;
    let rule = Keyed { name: "work", pick: total, admit: |x, _| x.work_total, dir, route: compose::neutral, needs: &[] };
    assert_eq!((rule.name(), rule.needs().len()), ("work", 0));
    let (graph, params) = (Graph::simple(&Parameters::default()), Parameters::default());
    rule.session(&Init { seed: 0, graph: &graph, params: &params, events: &[], now: 0.0 })
}

/// The default session admits the earliest submission; ties to the lowest id.
#[test]
fn the_default_admission_is_fifo_by_submission() {
    #[derive(Clone)]
    struct Plain;
    impl Session for Plain {}
    assert_eq!(first(&Plain, &[30.0, 10.0, 10.0, 10.0]), 0);
}

/// The key first: the most work, then the least. Ties (1 submitted at 0 and 2 at 3 hold the
/// same work) go to the earlier submission, at either end.
#[test]
fn a_keyed_admission_orders_by_its_key_and_breaks_ties_by_submission() {
    assert_eq!(first(keyed(Dir::Max).as_ref(), &[20.0, 30.0, 30.0, 10.0]), 1);
    assert_eq!(first(keyed(Dir::Min).as_ref(), &[20.0, 30.0, 30.0, 10.0]), 3);
    assert_eq!(first(keyed(Dir::Min).as_ref(), &[20.0, 10.0, 10.0, 30.0]), 1);
}
