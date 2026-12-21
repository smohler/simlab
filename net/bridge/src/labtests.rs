//! Tests for [`super`]: the device count, the kind table's coverage, and that
//! `dist_balance` actually reaches the layout. Split out of `lab.rs` the same way
//! `lib.rs` keeps `tests.rs` — included by `#[path]` because `src/` here is flat.

use super::*;

fn spec(bpa_num: usize, ipb_num: usize, dist_balance: f64) -> Facility {
    Facility {
        bpa_num,
        ipb_num,
        dist_balance,
        storage_capacity: 8,
        fail_rate: 0.0,
        downtime: 0.0,
        sim_duration: 480.0,
        seed: 7,
        time_factor: 1.0,
        time_budget_secs: 60,
        node_type_ratios: [0.2, 0.2, 0.2, 0.2, 0.2, 0.0],
        class_mix: crate::input::default_class_mix(),
        poll_interval_ms: 1000,
        scheduler: "fcfs".to_string(),
    }
}

/// The device types on one bench, sorted — a bench owns `ipb` consecutive slots.
fn bench_types(lab: &LabConfig, bench: usize, ipb: usize) -> Vec<String> {
    let mut types: Vec<String> = lab.equipment[bench * ipb..(bench + 1) * ipb]
        .iter()
        .map(|e| e.device_type.clone())
        .collect();
    types.sort();
    types
}

#[test]
fn device_count_is_bpa_times_ipb() {
    // Across balances, because the host's rounding fix-up is what makes this hold:
    // most per-slot counts round, and an unadjusted bench misses its own size.
    for &(bpa, ipb) in &[(1usize, 1usize), (3, 6), (10, 10), (12, 18), (5, 5), (2, 9)] {
        for &balance in &[0.0, 0.25, 0.5, 0.9, 1.0] {
            let lab = build(&spec(bpa, ipb, balance)).expect("a non-empty facility builds");
            assert_eq!(lab.equipment.len(), bpa * ipb, "{bpa}x{ipb} at balance {balance}");
        }
    }
}

/// An operation no device advertises makes the workflow unschedulable, which the
/// kernel expresses as a HANG rather than an error — so pin it, including in the
/// degenerate single-bench specialized layouts where the bench builds one slot only.
#[test]
fn every_host_kind_maps_to_a_covered_operation() {
    for &(bpa, ipb, bal) in &[(1usize, 1usize, 1.0f64), (1, 10, 1.0), (3, 6, 0.5), (10, 10, 0.0)] {
        let lab = build(&spec(bpa, ipb, bal)).expect("a non-empty facility builds");
        for kind in kind_names() {
            let op = operation_for(kind).expect("an advertised kind must resolve");
            assert!(
                lab.equipment.iter().any(|e| e.operations.contains(&op)),
                "kind '{kind}' -> {op} uncovered at {bpa}x{ipb} balance {bal}"
            );
        }
    }
}

/// The resilience hypothesis IS this difference. Identical spreads mean `dist_balance`
/// never reached the layout and distributed mode tests nothing. 5x5 because that is
/// where the host's interpolation is exact: fair share = 5/5 = 1 of every slot, so no
/// rounding fix-up can be mistaken for the effect being measured.
#[test]
fn mixed_and_specialized_benches_spread_differently() {
    let mixed = build(&spec(5, 5, 0.0)).unwrap();
    let specialized = build(&spec(5, 5, 1.0)).unwrap();
    let mixed_types: Vec<_> = (0..5).map(|b| bench_types(&mixed, b, 5)).collect();
    let spec_types: Vec<_> = (0..5).map(|b| bench_types(&specialized, b, 5)).collect();

    let every_slot = ["Multi/Long", "Multi/Short", "Single/Long", "Storage", "Trash"];

    assert_ne!(mixed_types, spec_types, "dist_balance does not reach the layout");
    assert!(mixed_types.iter().all(|b| *b == mixed_types[0]), "balance 0.0: benches are alike");
    assert_eq!(mixed_types[0], every_slot, "balance 0.0: one instrument of every slot per bench");
    assert!(spec_types.iter().all(|b| b.iter().all(|t| *t == b[0])), "balance 1.0: one slot each");
    assert_eq!(spec_types[3][0], "Multi/Long", "bench 3 must specialize in slot 3 % 5");
}

/// Never a default: a kind the host adds without updating the table must stop the run
/// loudly instead of being translated into somebody else's instrument.
#[test]
fn an_unknown_kind_is_rejected_and_names_it() {
    let err = operation_for("centrifuge").expect_err("an unmapped kind must not resolve");
    assert!(err.contains("unknown kind 'centrifuge'"), "{err}");
    assert!(err.contains("Multi/Long"), "the error must list the classes: {err}");
    assert_eq!(CLASS_OPS.len(), 6, "the four processing classes, Storage and Trash");
    assert!(kind_names().iter().all(|k| operation_for(k).is_ok()), "every listed kind resolves");
}

/// #139: a step names its class, on the fleet as in a file. The instrument words a file once
/// used are gone from the table, so they are refused here as the host refuses them; a class
/// reads in any case, spaces around the slash allowed, as the host reads it.
#[test]
fn the_retired_instrument_words_are_refused_and_a_class_reads_in_any_case() {
    for word in ["liquid", "liquidfast", "liquidslow", "incubate", "measure"] {
        assert!(operation_for(word).is_err(), "'{word}' is no class");
    }
    assert_eq!(operation_for("multi / long"), Ok(Operation::Dispense));
    assert_eq!(operation_for("storage"), Ok(Operation::Wait));
}

/// The Single/Long device is the random layout's measurement station AND its incubator,
/// so it advertises both operations, Read first; every other device advertises its class's
/// one operation, once.
#[test]
fn the_measuring_device_also_reads() {
    let lab = build(&spec(5, 5, 0.0)).unwrap();
    let ops = |t: &str| {
        let d = lab.equipment.iter().find(|e| e.device_type == t).expect("slot present");
        d.operations.clone()
    };
    assert_eq!(ops("Single/Long"), [Operation::Read, Operation::Incubate], "one Single/Long device");
    assert_eq!(ops("Multi/Short"), [Operation::Transfer], "the fast liquid handler");
    assert_eq!(ops("Storage"), [Operation::Wait], "storage does no chemistry");
    assert_eq!(ops("Trash"), [Operation::Wait], "nor does trash");
}

/// The whole table, pinned. `workflow::operation` (a submitted STEP's requested op) reads
/// it, and the host's `stamps::operation_name` must agree with it for a visit that does not
/// measure: a step whose op no device of that class advertises is silently scheduled onto
/// whichever other slot happens to list it, so the run finishes on the wrong instrument
/// class and only the reported numbers are wrong. That is not a failure any other assertion
/// in the batch catches.
#[test]
fn every_kind_maps_to_its_pinned_operation() {
    let want = [
        ("Storage", Operation::Wait),
        ("Single/Long", Operation::Incubate),
        ("Multi/Short", Operation::Transfer),
        ("Multi/Long", Operation::Dispense),
        ("Trash", Operation::Wait),
        ("Single/Short", Operation::Read),
    ];
    for (kind, op) in want {
        assert_eq!(operation_for(kind).unwrap(), op, "kind '{kind}'");
    }
    assert_eq!(kind_names().len(), want.len(), "a kind was added without pinning its operation");
}

/// #135, #139: storage is named Storage, and Single/Short is a reader of its own. The slot
/// the ratios call first is the storage hotel (`device_type` "Storage", advertising only
/// Wait); Single/Short is a slot of its own whose device registers under the host's name for
/// the class and reads, so a second class reads besides Single/Long. These ratios give
/// Single/Short no share, so no layout of them builds one.
#[test]
fn storage_is_named_storage_and_single_short_is_a_reader() {
    assert_eq!((slot_type(0), slot_ops(0)), ("Storage", vec![Operation::Wait]));
    assert_eq!((slot_type(5), slot_ops(5)), ("Single/Short", vec![Operation::Read]));
    let readers: Vec<usize> = (0..=5).filter(|&s| slot_ops(s).contains(&Operation::Read)).collect();
    assert_eq!(readers, [1, 5], "Single/Long and Single/Short read");
    for balance in [0.0, 0.5, 1.0] {
        let lab = build(&spec(6, 6, balance)).unwrap();
        assert!(lab.equipment.iter().all(|e| e.device_type != "Single/Short"), "balance {balance}");
    }
}

/// T-234 addresses devices by this convention, and so does
/// `devices.json` (`cluster::manifest`) — 1-based, gapless, flat across benches.
#[test]
fn device_ids_follow_the_sim_device_convention() {
    let lab = build(&spec(2, 3, 0.5)).unwrap();
    let ids: Vec<_> = lab.equipment.iter().map(|e| e.id.as_str()).collect();
    let want = ["sim-device-1", "sim-device-2", "sim-device-3", "sim-device-4", "sim-device-5",
        "sim-device-6"];
    assert_eq!(ids, want);
    assert!(lab.equipment.iter().all(|e| e.available), "a fresh facility is all up");
    assert_eq!(lab.name, "sim-facility-7", "the lab name must carry the spec's seed");
}

/// Zero instruments is a spec error, not an empty lab: an empty lab schedules nothing
/// and would hang exactly like an uncovered operation.
#[test]
fn a_facility_with_no_instruments_is_an_error() {
    let err = build(&spec(4, 0, 0.5)).expect_err("0 instruments must not build");
    assert!(err.contains("no instruments"), "{err}");
    assert!(build(&spec(0, 8, 0.5)).is_err(), "no benches means no instruments either");
}

/// A device advertising nothing is a device the scheduler can never place work on.
#[test]
fn every_device_advertises_at_least_one_operation() {
    for &balance in &[0.0, 0.5, 1.0] {
        let lab = build(&spec(5, 4, balance)).unwrap();
        assert!(lab.equipment.iter().all(|e| !e.operations.is_empty()), "balance {balance}");
    }
}

/// #128: a Single/Short share lays out readers as the host lays them out (`Parameters::node_types`):
/// the sixth slot, after trash on each bench, at its share of a mixed bench, and a whole bench of
/// its own in the rotation when benches specialize.
#[test]
fn a_single_short_share_lays_out_readers_as_the_host_does() {
    let mixed = Facility { node_type_ratios: [0.3, 0.2, 0.2, 0.1, 0.1, 0.1], ..spec(2, 10, 0.0) };
    let lab = build(&mixed).unwrap();
    let bench: Vec<&str> = lab.equipment[..10].iter().map(|e| e.device_type.as_str()).collect();
    assert_eq!(bench, ["Storage", "Storage", "Storage", "Single/Long", "Single/Long", "Multi/Short", "Multi/Short", "Multi/Long", "Trash", "Single/Short"]);
    let apart = Facility { node_type_ratios: [0.3, 0.2, 0.2, 0.1, 0.1, 0.1], ..spec(6, 4, 1.0) };
    assert_eq!(bench_types(&build(&apart).unwrap(), 5, 4), ["Single/Short"; 4]);
}
