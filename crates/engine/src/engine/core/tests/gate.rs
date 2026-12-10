//! The admission gate's stated semantics: a committed pick that does not fit blocks the gate
//! (head-of-line, no backfill) and the rule is not asked again until it is admitted; an
//! experiment larger than the facility enters alone and is owed slots; the barrier comes first.

use crate::engine::core::{Admission, Asks, Gate, Slots};
use std::cell::Cell;

/// Run the gate once with plate counts `plates[exp]`, FIFO picks counted in `asked`.
fn next(gate: &mut Gate, slots: &Slots, plates: &[usize], asked: &Cell<usize>) -> Option<Admission> {
    let count = |e: usize| plates[e];
    let mut pick = |_: &[usize], _: usize| {
        asked.set(asked.get() + 1);
        0
    };
    gate.next(slots, &mut Asks { plates: &count, pick: &mut pick, may: &|_| true, room: &|_| usize::MAX })
}

/// Admit and take every slotted plate on the first free node.
fn take(slots: &mut Slots, a: Admission) {
    (0..a.slotted).for_each(|_| slots.take(slots.free_nodes()[0]));
}

#[test]
fn a_committed_pick_that_does_not_fit_blocks_a_smaller_one_behind_it() {
    let (mut slots, mut gate, asked) = (Slots::new(vec![0], 4), Gate::default(), Cell::new(0));
    let plates = [3, 2, 1];
    gate.arrive(0);
    let a = next(&mut gate, &slots, &plates, &asked).expect("3 of 4 fit");
    take(&mut slots, a);
    gate.arrive(1);
    gate.arrive(2);
    assert_eq!(next(&mut gate, &slots, &plates, &asked), None, "2 plates, 1 slot free: blocked");
    assert_eq!(next(&mut gate, &slots, &plates, &asked), None, "experiment 2 would fit; no backfill");
    assert_eq!(asked.get(), 2, "asked once for 0, once for 1, not again while 1 is committed");
    gate.release(&mut slots, 0);
    let a = next(&mut gate, &slots, &plates, &asked);
    assert_eq!(a, Some(Admission { exp: 1, slotted: 2, owed: 0 }));
    assert_eq!((asked.get(), gate.backlog()), (2, &[2][..]));
}

#[test]
fn an_experiment_larger_than_the_facility_enters_alone_and_is_owed_slots() {
    let (mut slots, mut gate, asked) = (Slots::new(vec![0, 1], 2), Gate::default(), Cell::new(0));
    let plates = [1, 6, 1];
    gate.arrive(0);
    let a = next(&mut gate, &slots, &plates, &asked).expect("one plate fits");
    take(&mut slots, a);
    gate.arrive(1);
    assert_eq!(next(&mut gate, &slots, &plates, &asked), None, "not while experiment 0 is in");
    assert_eq!(gate.release(&mut slots, 0), None);
    gate.leave();
    let a = next(&mut gate, &slots, &plates, &asked).expect("alone, it enters");
    assert_eq!(a, Admission { exp: 1, slotted: 4, owed: 2 });
    take(&mut slots, a);
    gate.arrive(2);
    assert_eq!(gate.release(&mut slots, 1), Some(1), "its own plate's slot goes to its owed plate");
    assert_eq!(next(&mut gate, &slots, &plates, &asked), None, "nothing else while a plate is owed");
    assert_eq!(gate.release(&mut slots, 0), Some(1));
    assert_eq!((slots.in_use(), gate.release(&mut slots, 0)), (4, None), "owed nothing now: the slot is free");
    assert_eq!(next(&mut gate, &slots, &plates, &asked), Some(Admission { exp: 2, slotted: 1, owed: 0 }));
}

#[test]
fn the_barrier_is_asked_before_the_rule() {
    let (slots, mut gate, asked) = (Slots::new(vec![0], 4), Gate::default(), Cell::new(0));
    gate.arrive(0);
    let mut pick = |_: &[usize], _: usize| {
        asked.set(asked.get() + 1);
        0
    };
    let none = gate.next(&slots, &mut Asks { plates: &|_| 1, pick: &mut pick, may: &|_| false, room: &|_| usize::MAX });
    assert_eq!((none, asked.get(), gate.in_system()), (None, 0, 0));
}

#[test]
#[should_panic(expected = "released a slot it never gave")]
fn a_release_on_a_node_with_nothing_taken_panics() {
    Slots::new(vec![3], 2).release(3);
}

#[test]
#[should_panic(expected = "outside a backlog")]
fn a_pick_outside_the_backlog_panics() {
    let (slots, mut gate) = (Slots::new(vec![0], 4), Gate::default());
    gate.arrive(0);
    gate.next(&slots, &mut Asks { plates: &|_| 1, pick: &mut |_, _| 5, may: &|_| true, room: &|_| usize::MAX });
}
