//! The manifest's contract, from TOML text in to `Manifest` out. Inline text only: the
//! repository's example labs are exercised by the simulator's own suite, so this crate
//! stays testable on its own when it leaves the workspace.

use lab_manifest::{Capacity, Distribution, Duration, Error, Timing, parse};

const SMALL: &str = r#"
[lab]
name = "Tiny"

[transit]
within_bench = 0.5
between_benches = 3

[[bench]]
name = "Prep"
instruments = [
  { name = "Hotel", capacity = "storage", processing_time = 1 },
  { name = "Pipettor", capacity = "multi", duration = "long", processing_time = { distribution = "normal", mean = 12.0, std_dev = 1.5 } },
]

[[bench]]
name = "Read"
instruments = [
  { name = "Reader", capacity = "single", duration = "short", processing_time = { distribution = "uniform", min = 4.0, max = 8.0 } },
  { name = "Bin", capacity = "trash" },
]
"#;

fn invalid(text: &str) -> String {
    match parse(text) {
        Err(Error::Invalid(why)) => why,
        other => panic!("expected an Invalid refusal, got {other:?}"),
    }
}

fn parse_error(text: &str) -> String {
    match parse(text) {
        Err(Error::Parse(e)) => e.to_string(),
        other => panic!("expected a Parse refusal, got {other:?}"),
    }
}

#[test]
fn a_small_lab_parses_in_file_order() {
    let m = parse(SMALL).expect("valid");
    assert_eq!(m.lab.name.as_deref(), Some("Tiny"));
    assert_eq!((m.transit.within_bench, m.transit.between_benches), (Some(0.5), Some(3.0)));
    let names: Vec<(usize, &str)> = m.instruments().map(|(b, i)| (b, i.name.as_str())).collect();
    assert_eq!(names, [(0, "Hotel"), (0, "Pipettor"), (1, "Reader"), (1, "Bin")]);
}

#[test]
fn an_integer_time_is_minutes_and_a_table_is_a_distribution() {
    let m = parse(SMALL).unwrap();
    let times: Vec<Option<&Timing>> = m.instruments().map(|(_, i)| i.processing_time.as_ref()).collect();
    assert_eq!(times[0], Some(&Timing::Fixed(1.0)));
    assert_eq!(times[1], Some(&Timing::Distribution(Distribution::Normal { mean: 12.0, std_dev: 1.5 })));
    assert_eq!(times[3], None, "an omitted time stays omitted; the consumer picks the default");
}

#[test]
fn every_cell_of_the_cross_product_and_trash_parse_as_stated() {
    let cells = [
        ("single", Some("short"), Capacity::Single, Some(Duration::Short)),
        ("single", Some("long"), Capacity::Single, Some(Duration::Long)),
        ("multi", Some("short"), Capacity::Multi, Some(Duration::Short)),
        ("multi", Some("long"), Capacity::Multi, Some(Duration::Long)),
        ("trash", None, Capacity::Trash, None),
        ("storage", None, Capacity::Storage, None),
    ];
    for (cap, dur, want_cap, want_dur) in cells {
        let dur = dur.map(|d| format!(", duration = \"{d}\"")).unwrap_or_default();
        let text = format!("[[bench]]\nname = \"B\"\ninstruments = [{{ name = \"x\", capacity = \"{cap}\"{dur} }}]");
        let inst = &parse(&text).unwrap().benches[0].instruments[0];
        assert_eq!((inst.capacity, inst.duration), (want_cap, want_dur), "{cap}");
    }
}

#[test]
fn a_sample_capacity_without_a_duration_is_refused_not_inferred() {
    for cap in ["single", "multi"] {
        let why = invalid(&format!("[[bench]]\nname = \"B\"\ninstruments = [{{ name = \"x\", capacity = \"{cap}\" }}]"));
        assert!(why.contains("'x'") && why.contains("needs a duration"), "{why}");
    }
}

#[test]
fn trash_takes_no_duration() {
    let why = invalid("[[bench]]\nname = \"B\"\ninstruments = [{ name = \"bin\", capacity = \"trash\", duration = \"long\" }]");
    assert!(why.contains("'bin'") && why.contains("takes no duration"), "{why}");
}

#[test]
fn means_are_the_families_expected_values() {
    let cases = [
        (Distribution::Uniform { min: 4.0, max: 8.0 }, 6.0),
        (Distribution::Exponential { mean: 5.0 }, 5.0),
        (Distribution::Gamma { shape: 2.0, scale: 3.0 }, 6.0),
        (Distribution::Beta { alpha: 1.0, beta: 3.0, min: 0.0, max: 8.0 }, 2.0),
        (Distribution::LogNormal { mu: 0.0, sigma: 0.0 }, 1.0),
    ];
    for (d, want) in cases {
        assert!((d.mean() - want).abs() < 1e-12, "{d:?}");
    }
}

#[test]
fn a_misspelled_field_is_refused_not_ignored() {
    let e = parse_error("[[bench]]\nname = \"B\"\ninstruments = [{ name = \"x\", capacity = \"storage\", procesing_time = 3 }]");
    assert!(e.contains("procesing_time"), "{e}");
}

#[test]
fn an_unknown_capacity_or_duration_lists_the_valid_ones() {
    let e = parse_error("[[bench]]\nname = \"B\"\ninstruments = [{ name = \"x\", capacity = \"liquid\", duration = \"short\" }]");
    assert!(e.contains("liquid") && e.contains("single") && e.contains("multi") && e.contains("trash"), "{e}");
    let e = parse_error("[[bench]]\nname = \"B\"\ninstruments = [{ name = \"x\", capacity = \"single\", duration = \"medium\" }]");
    assert!(e.contains("medium") && e.contains("short") && e.contains("long"), "{e}");
}

#[test]
fn an_unknown_distribution_or_its_wrong_parameter_is_named() {
    let unknown = "[[bench]]\nname = \"B\"\ninstruments = [{ name = \"x\", capacity = \"multi\", duration = \"short\", processing_time = { distribution = \"weibull\", k = 1 } }]";
    assert!(parse_error(unknown).contains("weibull"));
    let wrong = "[[bench]]\nname = \"B\"\ninstruments = [{ name = \"x\", capacity = \"multi\", duration = \"short\", processing_time = { distribution = \"normal\", mean = 3, sd = 1 } }]";
    assert!(parse_error(wrong).contains("sd"));
}

#[test]
fn a_lab_without_benches_or_a_bench_without_instruments_is_refused() {
    assert!(invalid("[lab]\nname = \"empty\"").contains("no benches"));
    assert!(invalid("[[bench]]\nname = \"Lonely\"").contains("'Lonely' has no instruments"));
}

#[test]
fn blank_names_are_refused_with_their_position() {
    assert!(invalid("[[bench]]\nname = \" \"\ninstruments = [{ name = \"x\", capacity = \"trash\" }]").contains("bench #1"));
    let blank = "[[bench]]\nname = \"B\"\ninstruments = [{ name = \"a\", capacity = \"trash\" }, { name = \"\", capacity = \"trash\" }]";
    assert!(invalid(blank).contains("instrument #2"));
}

#[test]
fn an_impossible_time_names_the_bench_the_instrument_and_the_parameter() {
    let at = |t: &str| format!("[[bench]]\nname = \"Prep\"\ninstruments = [{{ name = \"STAR\", capacity = \"multi\", duration = \"short\", processing_time = {t} }}]");
    for (time, needle) in [
        ("0", "greater than 0"),
        ("-2.5", "greater than 0"),
        ("{ distribution = \"normal\", mean = 5, std_dev = -1 }", "std_dev"),
        ("{ distribution = \"uniform\", min = 9, max = 3 }", "less than max"),
        ("{ distribution = \"gamma\", shape = 0, scale = 1 }", "shape"),
        ("{ distribution = \"beta\", alpha = 1, beta = 1, min = 5, max = 5 }", "less than max"),
    ] {
        let why = invalid(&at(time));
        assert!(why.contains("'Prep'") && why.contains("'STAR'") && why.contains(needle), "{time}: {why}");
    }
}

#[test]
fn a_negative_transit_is_refused() {
    let text = "[transit]\nbetween_benches = -1\n[[bench]]\nname = \"B\"\ninstruments = [{ name = \"x\", capacity = \"trash\" }]";
    assert!(invalid(text).contains("between_benches"));
}

#[test]
fn duplicate_instrument_names_are_allowed_because_a_name_is_only_a_label() {
    let text = "[[bench]]\nname = \"B\"\ninstruments = [{ name = \"Reader\", capacity = \"single\", duration = \"short\" }, { name = \"Reader\", capacity = \"single\", duration = \"short\" }]";
    assert_eq!(parse(text).unwrap().benches[0].instruments.len(), 2);
}

/// A manifest written back out reads back the same — the format is also an output.
#[test]
fn a_manifest_round_trips_through_toml() {
    let m = parse(SMALL).unwrap();
    let text = toml::to_string(&m).expect("serializes");
    assert_eq!(parse(&text).expect("re-parses"), m);
}

#[test]
fn a_missing_file_names_its_path() {
    let e = lab_manifest::load(std::path::Path::new("/nonexistent/lab.toml")).unwrap_err();
    assert!(e.to_string().contains("/nonexistent/lab.toml"), "{e}");
}

/// The export is the format a person writes — one instrument per line, `name` first — and it
/// reads back as the same lab, distributions, omissions, escaping and all.
#[test]
fn the_toml_writer_round_trips_and_reads_like_a_hand_written_file() {
    let mut m = parse(SMALL).unwrap();
    m.benches[0].instruments[0].name = "Hotel \"North\" \\ 1".into();
    let text = lab_manifest::to_toml(&m);
    assert_eq!(parse(&text).expect(&text), m);
    assert!(text.contains("[[bench]]\nname = \"Prep\"\ninstruments = [\n  { name = "), "{text}");
    assert!(text.contains("processing_time = { distribution = \"normal\", mean = 12.0, std_dev = 1.5 }"), "{text}");
    assert!(text.contains("{ name = \"Bin\", capacity = \"trash\" }"), "{text}");
}

#[test]
fn a_deserialized_manifest_is_validated_on_request() {
    let mut m = parse(SMALL).unwrap();
    assert!(lab_manifest::validate(&m).is_ok());
    m.benches[1].instruments.clear();
    assert!(lab_manifest::validate(&m).unwrap_err().to_string().contains("'Read' has no instruments"));
}

#[test]
fn an_instrument_type_survives_the_round_trip_and_a_blank_one_is_refused() {
    let text = "[[bench]]\nname = \"A\"\ninstruments = [\n  { name = \"Cytomat 2\", capacity = \"single\", duration = \"long\", type = \"Incubator\" },\n]\n";
    let m = lab_manifest::parse(text).unwrap();
    assert_eq!(m.benches[0].instruments[0].instrument_type.as_deref(), Some("Incubator"));
    assert_eq!(lab_manifest::parse(&lab_manifest::to_toml(&m)).unwrap(), m);
    let blank = lab_manifest::parse(&text.replace("Incubator", " ")).unwrap_err().to_string();
    assert!(blank.contains("instrument 'Cytomat 2': a blank type"), "{blank}");
}

/// Issue #62: a lab past the instrument ceiling, or a storage instrument past the plate ceiling,
/// is refused by name. Both were accepted before the fix, and the graph is quadratic in
/// instruments.
#[test]
fn a_lab_past_the_ceilings_is_refused_by_name() {
    let one = r#"{ name = "R", capacity = "single", duration = "long" }"#;
    let many = vec![one; lab_manifest::MOST_INSTRUMENTS + 1].join(", ");
    let e = invalid(&format!("[[bench]]\nname = \"A\"\ninstruments = [{many}]"));
    assert!(e.contains("instruments") && e.contains("the most"), "{e}");
    let holds = lab_manifest::MOST_HOLDS + 1;
    let e = invalid(&format!("[[bench]]\nname = \"A\"\ninstruments = [{{ name = \"H\", capacity = \"storage\", holds = {holds} }}]"));
    assert!(e.contains("holds") && e.contains("the most"), "{e}");
}

/// Storage is stated as its own capacity and takes no duration, as trash takes none; `holds`
/// belongs to storage alone, so a Single/Short instrument (a processing class) stating it is
/// refused by name. Fails before storage had its own capacity.
#[test]
fn storage_is_its_own_capacity_and_holds_is_storages_alone() {
    let one = |inst: &str| format!("[[bench]]\nname = \"A\"\ninstruments = [{inst}]");
    let e = invalid(&one(r#"{ name = "H", capacity = "storage", duration = "short" }"#));
    assert!(e.contains("instrument 'H': capacity \"storage\" takes no duration"), "{e}");
    let e = invalid(&one(r#"{ name = "R", capacity = "single", duration = "short", holds = 4 }"#));
    assert!(e.contains("instrument 'R': holds is for a storage instrument (capacity = \"storage\")"), "{e}");
    assert_eq!(parse(&one(r#"{ name = "H", capacity = "storage", holds = 4 }"#)).unwrap().benches[0].instruments[0].holds, Some(4));
}

/// `[lab] measure` names the types that measure: at least one, none blank, each stated by a
/// single or multi instrument of the lab (case and spaces aside), any class. Fails before the
/// setting existed (`measure` was an unknown field of `[lab]`).
#[test]
fn the_measuring_types_are_types_the_lab_holds() {
    let lab = |measure: &str| format!("[lab]\nmeasure = {measure}\n[[bench]]\nname = \"A\"\ninstruments = [{{ name = \"H\", capacity = \"storage\", type = \"Hotel\" }}, {{ name = \"R\", capacity = \"single\", duration = \"short\", type = \"Plate reader\" }}, {{ name = \"K\", capacity = \"multi\", duration = \"long\", type = \"Stacker reader\" }}]");
    let m = parse(&lab(r#"["plate reader ", "Stacker reader"]"#)).expect("both held");
    assert_eq!(m.lab.measure.as_deref(), Some(&["plate reader ".to_string(), "Stacker reader".to_string()][..]));
    assert!(invalid(&lab("[]")).contains("[lab] measure is empty"));
    assert!(invalid(&lab(r#"[" "]"#)).contains("[lab] measure names a blank type"));
    let e = invalid(&lab(r#"["Imager"]"#));
    assert!(e.contains("names type \"Imager\", which no single or multi instrument of the lab states"), "{e}");
    assert!(invalid(&lab(r#"["Hotel"]"#)).contains("names type \"Hotel\""), "storage does not measure");
}
