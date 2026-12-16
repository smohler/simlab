//! `[[zone]]`: a zone's copies and batch limit, parsed, refused by name, and written back.

use lab_manifest::{parse, Error, Zone};

const CELL: &str = r#"
[[zone]]
name = "cell"
copies = 3
batches = 1

[[bench]]
name = "Cell"
zone = "cell"
instruments = [
  { name = "Hotel", capacity = "single", duration = "short", processing_time = 1 },
  { name = "Reader", capacity = "single", duration = "long", processing_time = 6 },
]

[[bench]]
name = "Bay"
instruments = [{ name = "Bin", capacity = "trash" }]
"#;

fn invalid(text: &str) -> String {
    match parse(text) {
        Err(Error::Invalid(why)) => why,
        other => panic!("expected an Invalid refusal, got {other:?}"),
    }
}

/// The table reads as stated, and the lab counts every copy's instruments: 2 x 3 + 1 = 7.
#[test]
fn a_zone_table_parses_and_counts_its_copies() {
    let m = parse(CELL).unwrap();
    assert_eq!(m.zones, [Zone { name: "cell".into(), copies: 3, batches: Some(1) }]);
    assert_eq!((m.copies_of(&m.benches[0]), m.copies_of(&m.benches[1]), m.built_count()), (3, 1, 7));
}

/// Absent `copies` is one copy, absent `batches` any number.
#[test]
fn copies_and_batches_default_to_one_copy_and_no_limit() {
    let m = parse(&CELL.replace("copies = 3\nbatches = 1\n", "")).unwrap();
    assert_eq!(m.zones, [Zone::named("cell")]);
}

/// Written out and read back, the table and each bench's zone are the same lab.
#[test]
fn a_zone_table_round_trips_through_the_writer() {
    let m = parse(CELL).unwrap();
    let text = lab_manifest::to_toml(&m);
    assert_eq!(parse(&text).expect(&text), m);
    assert!(text.contains("[[zone]]\nname = \"cell\"\ncopies = 3\nbatches = 1\n"), "{text}");
    assert!(text.contains("[[bench]]\nname = \"Cell\"\nzone = \"cell\"\ninstruments = ["), "{text}");
    let plain = parse(&CELL.replace("copies = 3\nbatches = 1\n", "")).unwrap();
    assert_eq!(parse(&lab_manifest::to_toml(&plain)).unwrap(), plain);
}

/// Each impossible table is refused, naming the field and the zone.
#[test]
fn an_impossible_zone_table_is_refused_by_name() {
    let e = invalid(&CELL.replace("copies = 3", "copies = 0"));
    assert!(e.contains("'cell'") && e.contains("copies must be at least 1"), "{e}");
    let e = invalid(&CELL.replace("batches = 1", "batches = 0"));
    assert!(e.contains("'cell'") && e.contains("batches must be at least 1"), "{e}");
    let e = invalid(&CELL.replace("name = \"cell\"", "name = \"pod\""));
    assert!(e.contains("'pod'") && e.contains("no bench is in zone \"pod\""), "{e}");
    let e = invalid(&CELL.replace("name = \"cell\"", "name = \" \""));
    assert!(e.contains("a blank name"), "{e}");
    let twice = CELL.replacen("[[zone]]", "[[zone]]\nname = \"cell\"\n\n[[zone]]", 1);
    assert!(invalid(&twice).contains("'cell' is stated twice"));
}

/// A misspelled field is a parse error, not a default.
#[test]
fn a_misspelled_zone_field_is_refused() {
    let e = parse(&CELL.replace("copies", "copys")).unwrap_err().to_string();
    assert!(e.contains("copys"), "{e}");
}

/// The instrument ceiling counts copies: 2 instruments x 600 copies + the bin is past it.
#[test]
fn the_instrument_ceiling_counts_every_copy() {
    let e = invalid(&CELL.replace("copies = 3", "copies = 600"));
    assert!(e.contains("1201 instruments") && e.contains("the most"), "{e}");
}
