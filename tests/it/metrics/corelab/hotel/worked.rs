//! A hotel worked by hand on `carry.rs`'s lab: a Store on bench A (a retrieval is 3 min, a
//! return 1), `Inc` on bench B, transit 1 min within a bench and 3 between, one arm (a carrier,
//! starting at the Store) and fcfs. `Inc` states `hotel = 1` and its arm's move takes the default
//! 0.5 min: a run whose plate waited in the slot takes 0.5 min more (the arm takes it in), and a
//! finished plate leaves the instrument 0.5 min after its run ends (the arm puts it in the slot).

use super::super::carry::{lab, starts, week, ONE_ARM};
use super::super::lab::{assert_sane, run_local, scenario, Ran};
use simlab::engine::{Carriers, HotelUse};
use simlab::scheduler::Fcfs;

/// The lab with a hotel of `b` slots at `Inc`, its arm's move the default.
pub fn hotel(carriers: &str, b: usize) -> String {
    lab(carriers).replace("processing_time = 5.0 }", &format!("processing_time = 5.0, hotel = {b} }}"))
}

fn carriers(r: &Ran) -> &Carriers {
    r.results.carriers.as_ref().expect("a lab with carriers reports them")
}

fn runs(r: &Ran, name: &str) -> Vec<(f64, f64)> {
    r.at(name).iter().map(|v| (v.start, v.end)).collect()
}

/// Two plates. WITHOUT a hotel (`carry.rs`): E0 is at Inc 6-11 and stays inside until the arm,
/// away fetching E1, takes it out at 12; E1 ends at 17 and stays inside until the arm, at the
/// Store, comes for it at 20: blocked 4 minutes. WITH `hotel = 1`: E0 is delivered into the slot
/// at 6 and the arm is free; the arm takes it in (Inc 6-11.5) while the carrier fetches E1. At
/// 11.5 the arm puts E0 into the slot (11.5-12). At 12 the carrier brings E1: the slot is taken
/// and Inc is free, so it hands E1 in itself (no arm move: 12-17), and takes E0 from the hotel,
/// home at 15. At 17 the arm puts E1 into the slot, free again, and the carrier collects it at 20.
/// Never blocked; the hotel was full 11.5-12 and 17-20 (3.5 min); three arm moves (E0 in, E0
/// out, E1 out), 1.5 min.
#[test]
fn a_finished_plate_goes_into_the_hotel_instead_of_blocking_its_instrument() {
    let bare = run_local(&Fcfs, scenario(&lab(ONE_ARM), week(2)));
    assert_eq!((runs(&bare, "Inc"), carriers(&bare).blocked_minutes), (vec![(6.0, 11.0), (12.0, 17.0)], 4.0));
    let r = run_local(&Fcfs, scenario(&hotel(ONE_ARM, 1), week(2)));
    assert_sane(&r);
    assert_eq!(runs(&r, "Inc"), [(6.0, 11.5), (12.0, 17.0)]);
    assert_eq!(starts(&r, "Store"), [0.0, 3.0, 15.0, 23.0]);
    let c = carriers(&r);
    assert_eq!((c.blocked_minutes, c.holding_minutes(), c.kinds[0].moves), (0.0, 0.0, 4));
    assert_eq!(c.hotels, Some(HotelUse { instruments: 1, slots: 1, full_minutes: 3.5, arm_moves: 3, arm_minutes: 1.5, swaps: 0 }));
}

/// Three plates. WITHOUT a hotel (`doors.rs`) the arm goes for E2 before E0's return, so E0
/// blocks Inc 11-18 and Inc starts E1 at 18 and E2 at 26. WITH `hotel = 1`: as above until 12,
/// when the carrier hands E1 in (12-17) and goes for E2 (asked at 9, before E0's return): Inc
/// does not wait for E0 to be taken away. At 17 E1 ends and the slot holds E0: no slot, no plate
/// waiting in it, so E1 waits INSIDE (blocked). At 18 the carrier brings E2, finds no room and
/// holds at the door; E1's return waits for a unit and the only one holds there, so it SWAPS
/// (`carry/swap.rs`): E2 goes in from the door (18-23) and the carrier takes E1 home (21). Then
/// it fetches E0 from the hotel at 24 (home at 27): at 23 E2 had ended with the slot still taken,
/// so it waited inside 23-24 and the arm put it in the slot at 24; collected at 30, home at 33.
/// Blocked 2 minutes (17-18, 23-24) against 13; full 11.5-30 (18.5 min); arm moves E0 in, E0 out
/// and E2 out.
#[test]
fn with_a_hotel_the_instrument_starts_the_next_plate_without_waiting_for_a_pickup() {
    let bare = run_local(&Fcfs, scenario(&lab(ONE_ARM), week(3)));
    assert_eq!((starts(&bare, "Inc"), carriers(&bare).blocked_minutes), (vec![6.0, 18.0, 26.0], 13.0));
    let r = run_local(&Fcfs, scenario(&hotel(ONE_ARM, 1), week(3)));
    assert_sane(&r);
    assert_eq!(runs(&r, "Inc"), [(6.0, 11.5), (12.0, 17.0), (18.0, 23.0)]);
    assert_eq!(starts(&r, "Store"), [0.0, 3.0, 6.0, 21.0, 27.0, 33.0]);
    let c = carriers(&r);
    assert_eq!((c.blocked_minutes, c.holding_minutes()), (2.0, 0.0));
    assert_eq!(c.hotels, Some(HotelUse { instruments: 1, slots: 1, full_minutes: 18.5, arm_moves: 3, arm_minutes: 1.5, swaps: 0 }));
}

/// `n` one-plate experiments at 0, each incubating 10 min, none measured.
fn long_week(n: usize) -> Vec<serde_json::Value> {
    let step = serde_json::json!({ "kind": "Single/Long", "samples": [0], "deps": [], "duration": 10.0 });
    vec![serde_json::json!({ "samples": 1, "submit_time": 0.0, "steps": [step], "measure": [] }); n]
}

/// The arm's SWAP. Three plates of 10 min, `hotel = 1`. E0 is delivered into the slot at 6 and
/// taken in (6-16.5); the carrier brings E1 into the slot at 12 (the hotel is full) and goes for
/// E2. At 16.5 E0 ends with the carrier away, no slot free and E1 waiting in the slot: the arm
/// swaps them, E1 in and E0 into its slot (16.5-17), and E1 runs 17-27.5 (its 0.5 min in). The
/// carrier brings E2 at 18 to a full hotel and a busy Inc, and holds at the door; at 27.5 E1 ends
/// with E0 still in the slot and nothing waiting in it, so E1 waits inside and the carrier swaps
/// at the door: E2 in (27.5-37.5), E1 home at 30.5. It fetches E0 from the hotel at 33.5 (home
/// 36.5); at 37.5 the arm puts E2 into the free slot and the carrier collects it at 40.5 (home
/// 43.5). WITHOUT a hotel E0 blocks Inc 16-18 waiting for the carrier and the runs start at 6,
/// 18 and 31.
#[test]
fn a_full_hotel_swaps_the_finished_plate_with_the_one_waiting_to_go_in() {
    let long = |text: String| text.replace("processing_time = 5.0", "processing_time = 10.0");
    let bare = run_local(&Fcfs, scenario(&long(lab(ONE_ARM)), long_week(3)));
    assert_eq!((starts(&bare, "Inc"), carriers(&bare).blocked_minutes), (vec![6.0, 18.0, 31.0], 8.0));
    let r = run_local(&Fcfs, scenario(&long(hotel(ONE_ARM, 1)), long_week(3)));
    assert_sane(&r);
    assert_eq!(runs(&r, "Inc"), [(6.0, 16.5), (17.0, 27.5), (27.5, 37.5)]);
    assert_eq!(starts(&r, "Store"), [0.0, 3.0, 6.0, 30.5, 36.5, 43.5]);
    let c = carriers(&r);
    assert_eq!((c.blocked_minutes, c.holding_minutes()), (0.0, 9.5));
    assert_eq!(c.hotels, Some(HotelUse { instruments: 1, slots: 1, full_minutes: 24.5, arm_moves: 4, arm_minutes: 2.0, swaps: 1 }));
}
