//! FIFO at an instrument (Q2) and the FIFO tie-break of every keyed pick. The queue is a real
//! `Server`'s, filled by `join` with ids from one `EntryIds`, the way the engine fills it.

use super::{entries, experiments};
use crate::engine::core::{EntryId, EntryIds, Experiments, LabState, Layout, Servers};
use crate::graph::Graph;
use crate::parameters::Parameters;
use crate::scheduler::compose;
use crate::scheduler::PickCtx;

/// Node 0's queue after `exps` join it in order at `ready`, ids continuing from `ids`.
fn queued(servers: &mut Servers, ids: &mut EntryIds, exps: &[usize], ready: f64) {
    entries(ids, exps, ready).into_iter().for_each(|e| servers.list[0].join(e));
}

/// Answer `f` on node 0's queue, as the engine builds the pick.
fn pick(servers: &Servers, exps: &Experiments, f: impl Fn(&PickCtx) -> usize) -> EntryId {
    let graph = Graph::simple(&Parameters::default());
    let layout = Layout::new(&graph);
    let lab = LabState { graph: &graph, servers, layout: &layout, carriers: &[] };
    let ctx = PickCtx { now: 50.0, node: 0, incumbent: None, waiting: &servers.list[0].queue, exps, lab: &lab };
    servers.list[0].queue[f(&ctx)].id
}

fn lab_exps(n: usize, minutes: &[f64]) -> Experiments {
    let graph = Graph::simple(&Parameters::default());
    experiments(&vec![0.0; n], minutes, &Layout::new(&graph))
}

/// Three joins at one instant: the first joined is served first, then the next.
#[test]
fn fifo_serves_the_first_joined_and_same_instant_ties_go_to_the_lowest_entry_id() {
    let (mut servers, mut ids) = (Servers::new(6), EntryIds::default());
    let exps = lab_exps(3, &[5.0, 5.0, 5.0]);
    queued(&mut servers, &mut ids, &[2, 0, 1], 10.0);
    assert_eq!(pick(&servers, &exps, compose::fifo), EntryId(0), "experiment 2 joined first");
    servers.list[0].take(0);
    assert_eq!(pick(&servers, &exps, compose::fifo), EntryId(1));
}

/// A later join waits behind an earlier one whatever its experiment id.
#[test]
fn fifo_orders_by_join_time_before_experiment_id() {
    let (mut servers, mut ids) = (Servers::new(6), EntryIds::default());
    let exps = lab_exps(3, &[5.0, 5.0, 5.0]);
    queued(&mut servers, &mut ids, &[2], 10.0);
    queued(&mut servers, &mut ids, &[0], 20.0);
    assert_eq!(pick(&servers, &exps, compose::fifo), EntryId(0));
}

/// Equal keys: the max and the min both serve the FIRST joined, never the last (bare
/// `max_by_key` keeps the last maximum, an accidental LCFS).
#[test]
fn equal_keys_go_to_the_first_joined_at_either_end() {
    let (mut servers, mut ids) = (Servers::new(6), EntryIds::default());
    let exps = lab_exps(4, &[5.0, 5.0, 5.0, 5.0]);
    queued(&mut servers, &mut ids, &[3, 1, 2, 0], 10.0);
    let total = |_: &_, x: &crate::engine::core::ExpView, _: f64| x.work_total;
    assert_eq!(pick(&servers, &exps, |c| compose::keyed_max(c, total)), EntryId(0));
    assert_eq!(pick(&servers, &exps, |c| compose::keyed_min(c, total)), EntryId(0));
}

/// The key decides first; among the keys' tied best, the first joined.
#[test]
fn a_key_orders_first_and_ties_among_the_best_go_fifo() {
    let (mut servers, mut ids) = (Servers::new(6), EntryIds::default());
    let exps = lab_exps(4, &[30.0, 10.0, 30.0, 10.0]);
    queued(&mut servers, &mut ids, &[0, 1, 2, 3], 10.0);
    let total = |_: &_, x: &crate::engine::core::ExpView, _: f64| x.work_total;
    assert_eq!(pick(&servers, &exps, |c| compose::keyed_max(c, total)), EntryId(0), "30 min: experiments 0 and 2, 0 joined first");
    assert_eq!(pick(&servers, &exps, |c| compose::keyed_min(c, total)), EntryId(1), "10 min: experiments 1 and 3, 1 joined first");
}

/// The server's stats follow every join, take, start and finish; a drain keeps join order.
#[test]
fn the_server_keeps_its_queued_minutes_jobs_and_plates_in_step() {
    let (mut servers, mut ids) = (Servers::new(1), EntryIds::default());
    let mut group = super::job(4).enter(ids.issue(), 0.0, 7.0);
    group.plates = 3;
    let s = &mut servers.list[0];
    s.join(group);
    queued(&mut servers, &mut ids, &[5, 6], 1.0);
    let s = &mut servers.list[0];
    assert_eq!((s.queued_minutes, s.jobs, s.plates), (27.0, 3, 5));
    let first = s.take(0);
    s.start(first, 8.0);
    assert_eq!((s.queued_minutes, s.jobs, s.plates, s.residual(2.0)), (20.0, 3, 5, 6.0));
    assert_eq!(s.finish(), Some(first));
    assert_eq!(s.drain().iter().map(|e| e.id).collect::<Vec<_>>(), vec![EntryId(1), EntryId(2)]);
    assert_eq!((s.queued_minutes, s.jobs, s.plates, s.dispatchable()), (0.0, 0, 0, false));
}

/// A server taken down hands back the entry in service (to be routed again, one more attempt),
/// is not dispatchable while down, and is idle again when repaired.
#[test]
fn a_server_down_hands_back_its_service_and_is_idle_when_up() {
    let (mut servers, mut ids) = (Servers::new(1), EntryIds::default());
    queued(&mut servers, &mut ids, &[1, 2], 0.0);
    let s = &mut servers.list[0];
    let first = s.take(0);
    s.start(first, 10.0);
    let back = s.down(30.0).expect("the service in progress");
    assert_eq!((back.retry(0).attempts, s.residual(5.0), s.dispatchable(), s.jobs), (1, 25.0, false, 1));
    s.up();
    assert!(s.dispatchable(), "repaired, with one still waiting");
}

/// A pinned entry a failure leaves in place goes back at its own id, not behind later joins, so
/// the queue stays in `EntryId` order (`failure.rs` `retry`).
#[test]
fn an_entry_put_back_after_a_failure_keeps_its_place_in_id_order() {
    let (mut servers, mut ids) = (Servers::new(6), EntryIds::default());
    queued(&mut servers, &mut ids, &[0, 1, 2], 10.0);
    let back = servers.list[0].take(0);
    servers.list[0].join(back);
    let order: Vec<EntryId> = servers.list[0].queue.iter().map(|e| e.id).collect();
    assert_eq!(order, vec![EntryId(0), EntryId(1), EntryId(2)]);
}

/// A failure moves every movable waiter and leaves the pinned ones: with two movable entries on
/// either side of a pinned one, the moved come back in join order and the pinned one stays. The
/// first cut took them front to back and panicked on the shifted index (found at slice 5b).
#[test]
fn a_failure_drains_every_movable_waiter_in_join_order_and_leaves_the_pinned() {
    let (mut servers, mut ids) = (Servers::new(1), EntryIds::default());
    queued(&mut servers, &mut ids, &[0, 1, 2], 10.0);
    servers.list[0].queue[1].visit = crate::engine::core::Visit::Return;
    let moved: Vec<EntryId> = servers.list[0].drain_movable().iter().map(|e| e.id).collect();
    assert_eq!(moved, vec![EntryId(0), EntryId(2)]);
    let left: Vec<EntryId> = servers.list[0].queue.iter().map(|e| e.id).collect();
    assert_eq!((left, servers.list[0].jobs), (vec![EntryId(1)], 1));
}

/// llf and srtf break a tie in favour of the experiment the instrument served last (the
/// incumbent), then first-come; without an incumbent a tie is plain FIFO.
#[test]
fn a_sticky_pick_breaks_a_tie_towards_the_incumbent_then_fifo() {
    let (mut servers, mut ids) = (Servers::new(6), EntryIds::default());
    let exps = lab_exps(3, &[5.0, 5.0, 5.0]);
    queued(&mut servers, &mut ids, &[0, 1, 2], 10.0);
    let graph = Graph::simple(&Parameters::default());
    let layout = Layout::new(&graph);
    let lab = LabState { graph: &graph, servers: &servers, layout: &layout, carriers: &[] };
    let at = |incumbent| {
        let ctx = PickCtx { now: 50.0, node: 0, incumbent, waiting: &servers.list[0].queue, exps: &exps, lab: &lab };
        servers.list[0].queue[compose::keyed_min_sticky(&ctx, |_, _, _| 1.0)].exp
    };
    assert_eq!((at(None), at(Some(2)), at(Some(7))), (0, 2, 0), "no incumbent: FIFO; incumbent 2: its entry; an absent one: FIFO");
    let by_key = |e: &crate::engine::core::Entry, _: &crate::engine::core::ExpView, _| if e.exp == 1 { 0.5 } else { 1.0 };
    let ctx = PickCtx { now: 50.0, node: 0, incumbent: Some(2), waiting: &servers.list[0].queue, exps: &exps, lab: &lab };
    assert_eq!(servers.list[0].queue[compose::keyed_min_sticky(&ctx, by_key)].exp, 1, "a smaller key beats the incumbent");
}
