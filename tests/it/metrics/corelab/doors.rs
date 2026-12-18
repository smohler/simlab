//! Holding at the door, blocking by finished plates, and stowing (`engine/core/carry/door.rs`,
//! `held.rs`), worked by hand on `carry.rs`'s lab: a Store on bench A (a retrieval is 3 min, a
//! return 1), `Inc` of 5 min on bench B, transit 1 min within a bench and 3 between.

use super::carry::{lab, starts, week, ONE_ARM};
use super::lab::{assert_sane, run_local, scenario, Ran};
use simlab::engine::Carriers;
use simlab::scheduler::Fcfs;

const TWO_ARMS: &str = "[[carrier]]\nname = \"Arm\"\nkind = \"robot\"\ncount = 2";

/// The lab with `stack` on Inc.
fn stacked(carriers: &str, stack: usize) -> String {
    lab(carriers).replace("processing_time = 5.0 }", &format!("processing_time = 5.0, stack = {stack} }}"))
}

fn carriers(r: &Ran) -> &Carriers {
    r.results.carriers.as_ref().expect("a lab with carriers reports them")
}

/// Early arrival. Two arms, no room beside Inc. Arm 0 brings E0 at 6 (Inc idle: it goes in) and
/// Inc serves it 6-11; arm 1 brings E1 at 9, while E0 is in service, and HOLDS it at the door.
/// At 11 arm 0, free at Inc, takes E0 out; E1 goes in at once and starts at 11, and arm 1 is free
/// after holding 2 minutes. Arm 0 was busy 3 + 3, arm 1 3 + 2 + 3 (E1's return at 16): 14 of 2 x
/// 20 minutes. Without a stack bound E1 waits in the queue and arm 1 is free at 9: the same starts.
#[test]
fn a_carrier_arriving_early_holds_the_plate_at_a_door_with_no_room() {
    let r = run_local(&Fcfs, scenario(&stacked(TWO_ARMS, 0), week(2)));
    assert_sane(&r);
    assert_eq!(starts(&r, "Inc"), [6.0, 11.0]);
    let arm = &carriers(&r).kinds[0];
    assert_eq!((arm.holding_minutes, arm.busy_minutes, arm.working_minutes, arm.busy_pct), (2.0, 14.0, 40.0, 35.0));
    assert_eq!(carriers(&r).blocked_minutes, 0.0);
    let roomy = run_local(&Fcfs, scenario(&lab(TWO_ARMS), week(2)));
    assert_eq!((starts(&roomy, "Inc"), carriers(&roomy).kinds[0].holding_minutes), (vec![6.0, 11.0], 0.0));
}

/// Late pickup. One arm, three plates. E0 is at Inc 6-11. The arm brings E1 at 12 and, the oldest
/// move first, goes for E2 (asked at 9) before E0's return (asked at 11): E2 reaches Inc at 18.
/// E0 waits inside until the arm takes it out at 18, and Inc starts nothing meanwhile, so E1,
/// waiting since 12, starts at 18: blocked 7 minutes. E1 ends at 23 and the arm, at the Store,
/// takes it out at 26 (E2 starts then); E2 ends at 31 and is taken out at 34: 13 minutes blocked.
#[test]
fn a_finished_plate_blocks_its_instrument_until_a_carrier_takes_it() {
    let r = run_local(&Fcfs, scenario(&lab(ONE_ARM), week(3)));
    assert_sane(&r);
    assert_eq!(starts(&r, "Inc"), [6.0, 18.0, 26.0]);
    assert_eq!(starts(&r, "Store"), [0.0, 3.0, 6.0, 21.0, 29.0, 37.0]);
    assert_eq!((carriers(&r).blocked_minutes, carriers(&r).kinds[0].moves), (13.0, 6));
}

/// Two plates: plate 0 incubates, plate 1 incubates, then both go through `LH` together. Plate 0
/// ends at Inc at 11 and its next step waits for plate 1, which needs Inc. Kept inside, it would
/// block Inc for ever; it is STOWED: the arm takes it out at 12 (it was bringing plate 1) and
/// home by 15 (parked 15-16), and Inc serves plate 1 12-17. Then one trip fetches the pair, from
/// the Store, the farther, to LH at 20 (LH 20-22), and the arm takes them home one at a time:
/// plate 0 at 22, plate 1 at 28. Blocked 1 minute at Inc and 6 at LH.
#[test]
fn a_plate_waiting_for_its_sibling_goes_home_instead_of_blocking() {
    let lh = lab(ONE_ARM).replace("processing_time = 5.0 }]", "processing_time = 5.0 }, { name = \"LH\", capacity = \"multi\", duration = \"short\", processing_time = 2.0 }]");
    let inc = |p: u16| serde_json::json!({ "kind": "incubate", "samples": [p], "deps": [], "duration": 5.0 });
    let both = serde_json::json!({ "kind": "liquid", "samples": [0, 1], "deps": [0, 1], "duration": 2.0 });
    let exp = serde_json::json!({ "samples": 2, "submit_time": 0.0, "steps": [inc(0), inc(1), both], "measure": [] });
    let r = run_local(&Fcfs, scenario(&lh, vec![exp]));
    assert_sane(&r);
    assert_eq!((starts(&r, "Inc"), starts(&r, "LH")), (vec![6.0, 12.0], vec![20.0, 20.0]));
    assert_eq!(starts(&r, "Store"), [0.0, 3.0, 15.0, 25.0, 31.0]);
    assert_eq!((carriers(&r).blocked_minutes, carriers(&r).kinds[0].moves), (7.0, 6));
}

/// Five plates, two arms. Inc serves them at 6, 11, 17, 22 and 30, and at most two wait beside it
/// (E3 and E4 at 21): with a stack of 4 no arm ever holds, and the run is the run with no bound.
#[test]
fn a_stack_never_holds_while_it_has_room() {
    let free = run_local(&Fcfs, scenario(&lab(TWO_ARMS), week(5)));
    let four = run_local(&Fcfs, scenario(&stacked(TWO_ARMS, 4), week(5)));
    assert_sane(&four);
    assert_eq!(starts(&four, "Inc"), [6.0, 11.0, 17.0, 22.0, 30.0]);
    assert_eq!(starts(&four, "Inc"), starts(&free, "Inc"));
    assert_eq!(carriers(&four).kinds[0].holding_minutes, 0.0);
}
