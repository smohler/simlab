//! `[[carrier]]` and an instrument's `stack` and `hotel`: parsed, refused by name, and written back.

use lab_manifest::{parse, to_toml, CarrierKind, Error};

/// Two benches; `carriers` is put before them, `stack` on the reader.
fn lab(carriers: &str, stack: &str) -> String {
    format!(
        "{carriers}\n[[bench]]\nname = \"A\"\ninstruments = [\n  {{ name = \"S\", capacity = \"storage\" }},\n  {{ name = \"R\", capacity = \"single\", duration = \"long\"{stack} }},\n  {{ name = \"T\", capacity = \"trash\" }},\n]\n[[bench]]\nname = \"B\"\ninstruments = [{{ name = \"S2\", capacity = \"storage\" }}]\n"
    )
}

const ARM_AND_TECH: &str = "[[carrier]]\nname = \"Arm\"\nkind = \"robot\"\ncount = 1\nbenches = [\"A\"]\n[[carrier]]\nname = \"Tech\"\nkind = \"person\"\ncount = 2\nhours = \"08:00-18:00\"";

fn invalid(text: &str) -> String {
    match parse(text) {
        Err(Error::Invalid(why)) => why,
        other => panic!("expected an Invalid refusal, got {other:?}"),
    }
}

/// A lab that states neither reads as before: no carrier, no stack.
#[test]
fn a_lab_without_carriers_or_stacks_reads_as_before() {
    let m = parse(&lab("", "")).expect("valid");
    assert!(m.carriers.is_empty());
    assert!(m.instruments().all(|(_, i)| i.stack.is_none()));
    assert!(!to_toml(&m).contains("carrier") && !to_toml(&m).contains("stack"));
}

/// An arm on one bench and two people everywhere on a shift; a reader with no room beside it.
#[test]
fn carriers_and_a_stack_read_as_stated() {
    let m = parse(&lab(ARM_AND_TECH, ", stack = 0")).expect("valid");
    let got: Vec<_> = m.carriers.iter().map(|c| (c.name.as_str(), c.kind, c.count, c.hours.as_deref())).collect();
    assert_eq!(got, [("Arm", CarrierKind::Robot, 1, None), ("Tech", CarrierKind::Person, 2, Some("08:00-18:00"))]);
    assert!(m.carriers[0].serves("A") && !m.carriers[0].serves("B") && m.carriers[1].serves("B"));
    assert_eq!(m.benches[0].instruments[1].stack, Some(0));
}

/// What the writer prints reads back as the same lab, the tables where a person looks for them.
#[test]
fn carriers_and_a_stack_are_written_back() {
    let m = parse(&lab(ARM_AND_TECH, ", stack = 3")).expect("valid");
    let text = to_toml(&m);
    assert_eq!(parse(&text).expect(&text), m, "{text}");
    assert!(text.contains("[[carrier]]\nname = \"Arm\"\nkind = \"robot\"\ncount = 1\nbenches = [\"A\"]\n"), "{text}");
    assert!(text.contains("{ name = \"R\", capacity = \"single\", duration = \"long\", stack = 3 }"), "{text}");
}

/// Each carrier is checked against the lab, and the refusal names it.
#[test]
fn a_wrong_carrier_is_refused_by_name() {
    let arm = |more: &str| format!("[[carrier]]\nname = \"Arm\"\nkind = \"robot\"\ncount = 1\n{more}");
    assert!(invalid(&lab(&arm("benches = [\"Z\"]"), "")).contains("[[carrier]] 'Arm': names bench Z, which the lab does not have"));
    assert!(invalid(&lab(&arm("benches = []"), "")).contains("'Arm': benches is empty"));
    assert!(invalid(&lab(&arm("hours = \"9-5\""), "")).contains("[[carrier]] 'Arm': hours \"9-5\""));
    assert!(invalid(&lab(&arm("").replace("count = 1", "count = 0"), "")).contains("'Arm': count must be from 1"));
    assert!(invalid(&lab(&format!("{}\n{}", arm(""), arm("")), "")).contains("[[carrier]] 'Arm' is stated twice"));
    assert!(matches!(parse(&lab(&arm("kind = \"drone\""), "")), Err(Error::Parse(_))));
}

/// When any carrier is stated, every bench and every pair of benches a plan may need is served
/// by one kind, or the refusal names the bench or the pair that is not.
#[test]
fn a_pair_of_benches_no_carrier_serves_is_named() {
    let arm = |name: &str, bench: &str| format!("[[carrier]]\nname = \"{name}\"\nkind = \"robot\"\ncount = 1\nbenches = [\"{bench}\"]\n");
    assert!(invalid(&lab(&arm("ArmB", "B"), "")).contains("no [[carrier]] serves bench A:"));
    let two = format!("{}{}", arm("ArmA", "A"), arm("ArmB", "B"));
    assert!(invalid(&lab(&two, "")).contains("no [[carrier]] serves both bench A and bench B"));
}

/// Zones change nothing: an experiment in no zone may use the benches of any, so an arm per zone
/// still needs a carrier that serves both.
#[test]
fn benches_of_two_zones_still_need_a_shared_carrier() {
    let zoned = lab("", "").replace("name = \"A\"\n", "name = \"A\"\nzone = \"x\"\n").replace("name = \"B\"\n", "name = \"B\"\nzone = \"y\"\n");
    let arm = |name: &str, bench: &str| format!("[[carrier]]\nname = \"{name}\"\nkind = \"robot\"\ncount = 1\nbenches = [\"{bench}\"]\n");
    let arms = format!("{}{}", arm("ArmA", "A"), arm("ArmB", "B"));
    assert!(invalid(&format!("{arms}{zoned}")).contains("serves both bench A and bench B"));
    parse(&format!("{arms}[[carrier]]\nname = \"Tech\"\nkind = \"person\"\ncount = 1\n{zoned}")).expect("a person for the whole lab");
}

/// `stack` is for an instrument that works on plates, on a lab with carriers.
#[test]
fn a_stack_on_storage_or_a_chute_or_without_carriers_is_refused() {
    let storage = lab(ARM_AND_TECH, "").replace("name = \"S\", capacity = \"storage\"", "name = \"S\", capacity = \"storage\", stack = 1");
    assert!(invalid(&storage).contains("bench 'A', instrument 'S': stack is for an instrument that works on plates; storage states holds"));
    let alone = invalid(&lab("", ", stack = 2"));
    assert!(alone.contains("bench 'A', instrument 'R': stack needs a [[carrier]]"), "{alone}");
    let chute = lab(ARM_AND_TECH, "").replace("capacity = \"trash\"", "capacity = \"trash\", stack = 1");
    assert!(invalid(&chute).contains("instrument 'T': stack is for an instrument that works on plates, not a disposal point"));
}

/// A hotel of 2 slots with the arm's minutes stated, and one with them left out: read as stated
/// and written back after `stack`, the arm's minutes only where the file states them.
#[test]
fn a_hotel_reads_and_writes_back_as_stated() {
    let m = parse(&lab(ARM_AND_TECH, ", hotel = 2, hotel_arm = 0.25")).expect("valid");
    let r = &m.benches[0].instruments[1];
    assert_eq!((r.hotel, r.hotel_arm, r.stack), (Some(2), Some(0.25), None));
    let text = to_toml(&m);
    assert!(text.contains("{ name = \"R\", capacity = \"single\", duration = \"long\", hotel = 2, hotel_arm = 0.25 }"), "{text}");
    assert_eq!(parse(&text).expect(&text), m);
    let plain = parse(&lab(ARM_AND_TECH, ", hotel = 1")).expect("valid");
    assert_eq!((plain.benches[0].instruments[1].hotel_arm, lab_manifest::DEFAULT_HOTEL_ARM), (None, 0.5));
}

/// A hotel is refused by name: with no slot, beside a stack, on storage or a chute, without
/// carriers; and its arm's minutes without a hotel or below 0.
#[test]
fn a_wrong_hotel_is_refused_by_name() {
    let refused = |more: &str| invalid(&lab(ARM_AND_TECH, more));
    assert!(refused(", hotel = 0").contains("instrument 'R': hotel needs 1 slot or more"));
    assert!(refused(", hotel = 2, stack = 1").contains("instrument 'R': states both stack and hotel"));
    assert!(refused(", hotel_arm = 1.0").contains("instrument 'R': hotel_arm is the minutes of a hotel's arm; it needs a hotel"));
    assert!(refused(", hotel = 1, hotel_arm = -1.0").contains("instrument 'R': hotel_arm must be 0 or more minutes, got -1"));
    let storage = lab(ARM_AND_TECH, "").replace("name = \"S\", capacity = \"storage\" }", "name = \"S\", capacity = \"storage\", hotel = 2 }");
    assert!(invalid(&storage).contains("instrument 'S': hotel is for an instrument that works on plates; storage states holds"));
    let chute = lab(ARM_AND_TECH, "").replace("capacity = \"trash\"", "capacity = \"trash\", hotel = 1");
    assert!(invalid(&chute).contains("instrument 'T': hotel is for an instrument that works on plates, not a disposal point"));
    assert!(invalid(&lab("", ", hotel = 2")).contains("bench 'A', instrument 'R': hotel needs a [[carrier]]"));
}

/// A Single/Short instrument is a processing instrument, so it may state a `stack` or a `hotel`
/// as any other class may; only storage (`capacity = "storage"`) is refused them. Fails before
/// storage had its own capacity, when single/short WAS storage and both were refused.
#[test]
fn a_single_short_reader_may_state_a_stack_or_a_hotel() {
    let reader = |more: &str| lab(ARM_AND_TECH, "").replace("name = \"R\", capacity = \"single\", duration = \"long\"", &format!("name = \"R\", capacity = \"single\", duration = \"short\"{more}"));
    for more in [", stack = 2", ", hotel = 3"] {
        let m = parse(&reader(more)).unwrap_or_else(|e| panic!("{more}: {e}"));
        let r = &m.benches[0].instruments[1];
        assert_eq!((r.capacity, r.duration), (lab_manifest::Capacity::Single, Some(lab_manifest::Duration::Short)), "{more}");
    }
}
