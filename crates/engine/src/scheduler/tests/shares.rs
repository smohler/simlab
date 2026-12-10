//! The fair-share ledger (`scheduler/shares.rs`): who is backlogged, the tickets they hold, the
//! place a client keeps while away, and the GPS virtual clock. The rules built on it are pinned
//! against their textbooks in `tests/it/textbook/share/`.

use crate::scheduler::shares::{Entered, Lane};

#[test]
fn a_client_is_backlogged_from_its_first_entry_to_its_last() {
    let mut lane = Lane::default();
    assert_eq!(lane.enter(7, 100.0), Entered::Fresh);
    assert_eq!(lane.enter(7, 100.0), Entered::Present);
    assert_eq!(lane.weight(), 100.0, "two entries of one client count its tickets once");
    lane.exit(7);
    assert_eq!(lane.weight(), 100.0, "still one entry queued");
    lane.exit(7);
    assert_eq!(lane.weight(), 0.0);
    assert_eq!(lane.enter(7, 100.0), Entered::Woke);
}

#[test]
fn a_departing_client_keeps_its_distance_from_the_clock() {
    let mut lane = Lane::default();
    lane.clock = 30.0;
    lane.enter(1, 10.0);
    lane.set(1, 42.0);
    lane.exit(1);
    assert_eq!(lane.remain(1), 12.0);
    assert_eq!(lane.least(), None, "nobody is backlogged");
}

/// V runs at 1 / (backlogged tickets) and holds while nobody is backlogged: the idle stretch
/// earns nothing.
#[test]
fn the_virtual_clock_runs_at_one_over_the_backlogged_tickets_and_holds_when_idle() {
    let mut lane = Lane::default();
    lane.advance(10.0);
    assert_eq!(lane.clock, 0.0, "idle: V holds");
    lane.enter(1, 100.0);
    lane.enter(2, 300.0);
    lane.advance(50.0);
    assert!((lane.clock - 40.0 / 400.0).abs() < 1e-12, "{}", lane.clock);
}

/// An exit of a client that is not backlogged (an entry counted twice by a caller) changes nothing.
#[test]
fn an_unmatched_exit_is_ignored() {
    let mut lane = Lane::default();
    lane.exit(3);
    lane.enter(1, 5.0);
    lane.exit(1);
    lane.exit(1);
    assert_eq!(lane.weight(), 0.0);
}
