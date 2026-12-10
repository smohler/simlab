//! The ring with no process in the way.
//!
//! Every claim is made against a [`Journal`] instance rather than the static slot: one process
//! runs the whole suite and `say` is called from any test that runs a simulation, so a claim
//! about the slot's contents would be a claim about other tests' output.

use super::*;
use proptest::prelude::*;

fn filled(n: usize) -> Journal {
    let mut journal = Journal::new();
    for i in 0..n {
        journal.push(format!("line {i}"));
    }
    journal
}

#[test]
fn a_line_is_readable_from_the_start_of_the_run() {
    let tail = filled(3).tail(0);
    assert_eq!(tail.lines, ["line 0", "line 1", "line 2"]);
    assert_eq!((tail.from, tail.next), (0, 3));
}

/// What live-tailing actually needs: a second poll carrying the cursor back returns only what is
/// new. Re-sending every line would make the view flicker and grow without bound.
#[test]
fn the_cursor_returns_only_what_is_new() {
    let mut journal = filled(2);
    let first = journal.tail(0);
    journal.push("line 2".into());
    let second = journal.tail(first.next);
    assert_eq!(second.lines, ["line 2"]);
    assert_eq!((second.from, second.next), (2, 3));
}

#[test]
fn a_poll_with_nothing_new_answers_empty_at_the_same_cursor() {
    let tail = filled(4).tail(4);
    assert!(tail.lines.is_empty(), "{:?}", tail.lines);
    assert_eq!((tail.from, tail.next), (4, 4));
}

/// The bound is the point of the type, so it is asserted rather than assumed: `KEEP` lines are
/// held and the OLDEST go, because a log view reads the newest.
#[test]
fn the_bound_holds_and_discards_the_oldest() {
    let journal = filled(KEEP + 5);
    let tail = journal.tail(0);
    assert_eq!(tail.lines.len(), KEEP);
    assert_eq!(tail.lines[0], "line 5", "the newest are what a log view wants");
    assert_eq!(tail.next, KEEP + 5, "the cursor counts what was written, not what was kept");
}

/// A truncation must be legible, for `logs.ts`'s stated reason: a silently cut record reads as a
/// short run. `from` past the requested `since` is the whole of that signal, so it has to move.
#[test]
fn a_caller_can_tell_exactly_how_many_lines_were_cut() {
    let tail = filled(KEEP + 7).tail(2);
    assert_eq!(tail.from, 7, "asked from 2, answered from 7: five lines gone");
    assert_eq!(tail.from - 2, 5);
}

/// A cursor from a process that has since restarted is early, not wrong: answering empty lets the
/// poller resynchronise on `next`, where a panic or a wrapped subtraction would end the tail.
#[test]
fn a_cursor_past_the_end_answers_empty_rather_than_failing() {
    let tail = filled(3).tail(99);
    assert!(tail.lines.is_empty());
    assert_eq!((tail.from, tail.next), (3, 3));
}

proptest! {
    /// The identity a tail rests on: `from + lines.len() == next` for ANY cursor against ANY
    /// history. Break it and a poller either loses lines it never saw or re-reads ones it has,
    /// and both look like the run itself misbehaving.
    #[test]
    fn a_tail_accounts_for_every_line_it_did_not_return(
        written in 0usize..600, since in 0usize..600,
    ) {
        let tail = filled(written).tail(since);
        prop_assert_eq!(tail.from + tail.lines.len(), tail.next);
        prop_assert_eq!(tail.next, written);
        prop_assert!(tail.lines.len() <= KEEP);
        let ahead = tail.from >= since || tail.from == tail.next;
        prop_assert!(ahead, "a tail may skip ahead or sit at the end, never go back");
    }

    /// Polling in steps must see exactly what one poll of the whole history sees, or a live view
    /// and a reload would disagree about the same run. Held BELOW [`KEEP`] on purpose (30 batches
    /// of at most 8): above it one poll honestly shows less, which is the truncation pinned above.
    #[test]
    fn tailing_in_steps_reads_the_same_lines_as_one_poll(steps in prop::collection::vec(1usize..9, 0..30)) {
        let (mut journal, mut seen, mut cursor) = (Journal::new(), Vec::new(), 0);
        for (batch, count) in steps.iter().enumerate() {
            for i in 0..*count {
                journal.push(format!("{batch}.{i}"));
            }
            let tail = journal.tail(cursor);
            seen.extend(tail.lines);
            cursor = tail.next;
        }
        prop_assert_eq!(seen, journal.tail(0).lines);
    }
}
