//! `to_toml` writes every field the reader takes: a lab that states all of them reads back as the
//! same lab. Before this, the operators and each instrument's operating fields (hours, failures,
//! repair, setup, batch, attended minutes, storage holds) were dropped, so a lab printed by
//! `--size-lab --pick` was not the lab its row measured.

use lab_manifest::{parse, to_toml, validate};

/// Every top-level table and every instrument field, each away from its default.
const EVERYTHING: &str = r#"
[lab]
name = "All fields"
measure = ["Plate reader"]

[transit]
within_bench = 0.5
between_benches = 3.0

[operators]
count = 2
hours = "08:00-18:00"

[[zone]]
name = "cell"
copies = 2
batches = 1

[[carrier]]
name = "Arm"
kind = "robot"
count = 2
benches = ["Cell"]
hours = "06:00-22:00"

[[carrier]]
name = "Tech"
kind = "person"
count = 1

[[bench]]
name = "Store"
instruments = [
  { name = "Fridge", capacity = "storage", processing_time = 1.0, holds = 40 },
  { name = "Bin", capacity = "trash" },
]

[[bench]]
name = "Cell"
zone = "cell"
instruments = [
  { name = "Handler", capacity = "multi", duration = "short", type = "Liquid handler", processing_time = { distribution = "uniform", min = 10.0, max = 14.0 }, hours = "07:00-19:00", finish_in_hours = true, fail_rate = 0.01, mtbf = 20160.0, repair = { distribution = "exponential", mean = 90.0 }, setup = { minutes = 36.8, items = 10, lasts = 480.0, until_close = true }, batch = 4, batch_wait = 30.0, load = 5.0, unload = 4.0 },
  { name = "Reader", capacity = "single", duration = "long", type = "Plate reader", processing_time = 6.0, fail_rate = 0.0, repair = 45.0, stack = 2 },
]
"#;

#[test]
fn a_lab_stating_every_field_reads_back_as_the_same_lab() {
    let m = parse(EVERYTHING).expect("the fixture parses");
    validate(&m).expect("the fixture is a valid lab");
    let text = to_toml(&m);
    assert_eq!(parse(&text).expect(&text), m, "{text}");
}

/// The operators come out as a table of their own, and an instrument's fields stay on its line,
/// `name` first, its class and time before its operating fields.
#[test]
fn operators_and_operating_fields_are_written_where_a_person_looks() {
    let text = to_toml(&parse(EVERYTHING).unwrap());
    assert!(text.contains("[operators]\ncount = 2\nhours = \"08:00-18:00\"\n"), "{text}");
    let handler = text.lines().find(|l| l.contains("\"Handler\"")).expect(&text);
    assert!(handler.starts_with("  { name = \"Handler\", capacity = \"multi\", duration = \"short\", type = \"Liquid handler\", processing_time = { distribution = \"uniform\""), "{handler}");
    assert!(handler.contains("repair = { distribution = \"exponential\", mean = 90.0 }"), "{handler}");
    assert!(handler.contains("finish_in_hours = true") && handler.contains("batch = 4"), "{handler}");
}

/// `[lab] measure` is written under the lab's name, as the list it was read from.
#[test]
fn the_measuring_types_are_written_in_the_lab_table() {
    let text = to_toml(&parse(EVERYTHING).unwrap());
    assert!(text.starts_with("[lab]\nname = \"All fields\"\nmeasure = [\"Plate reader\"]\n"), "{text}");
}
