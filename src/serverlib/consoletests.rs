//! The wire shape a Logs tail reads, pinned because the poller depends on names a serde attribute
//! could change silently: `lines`, and the two cursors that tell it where it is.
//!
//! Asserted against a [`Journal`] instance, never the process slot — every test that runs a
//! simulation writes to that slot, so its contents are not this test's to claim (see
//! [`crate::journal`]).

use super::*;
use crate::journal::Journal;

fn recorded() -> Journal {
    let mut journal = Journal::new();
    journal.push("fleet: bringing up 8 devices".into());
    journal.push("fleet: 1 visits done, 0 refused, 1 in flight".into());
    journal
}

#[test]
fn a_tail_names_its_lines_and_both_cursors() {
    let body = serde_json::to_string(&recorded().tail(0)).expect("serialize");
    for key in ["lines", "from", "next"] {
        assert!(body.contains(&format!("\"{key}\"")), "{key} missing from {body}");
    }
}

/// Lines travel as plain strings, in order, byte for byte. Anything richer — a level, a timestamp,
/// a parsed prefix — would be this module inventing structure the host never printed.
#[test]
fn the_lines_are_the_bytes_the_terminal_showed() {
    let body = serde_json::to_string(&recorded().tail(0)).expect("serialize");
    assert!(body.contains("\"fleet: bringing up 8 devices\""), "{body}");
    assert!(body.contains("\"next\":2"), "the cursor counts lines written: {body}");
}

/// An empty tail is `[]` and not `null`: "this process has said nothing" and "the tail is
/// unavailable" are different facts, and a poller that conflates them stops polling.
#[test]
fn a_silent_process_answers_an_empty_list_rather_than_null() {
    let body = serde_json::to_string(&Journal::new().tail(0)).expect("serialize");
    assert!(body.contains("\"lines\":[]"), "{body}");
    assert!(body.contains("\"next\":0"), "{body}");
}

/// The one claim about the route itself, and the only one it can honestly make against a slot
/// every other test writes to: it reads the process journal and the cursors it hands back add up.
/// That the lines are the run's own is proven live, against a real fleet.
#[test]
fn the_route_reads_the_process_journal_and_hands_back_a_consistent_cursor() {
    let tail = console_impl(0).into_inner();
    assert_eq!(tail.from + tail.lines.len(), tail.next);
    assert!(console_impl(tail.next).into_inner().lines.is_empty(), "a cursor at the end is empty");
}
