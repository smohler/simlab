//! A declared lab becomes exactly the graph it describes, is timed by its own instruments,
//! and leaves every statistical graph's draws where they were.

use super::*;
use crate::graph::{MEASUREMENT_TRAITS, TRASH_TRAITS};
use rand::SeedableRng;
use rand::rngs::StdRng;

const LAB: &str = r#"
[lab]
name = "Unit"
[transit]
within_bench = 0.25
between_benches = 7
[[bench]]
name = "Prep"
instruments = [
  { name = "Hotel", capacity = "storage", processing_time = 2 },
  { name = "Centrifuge", capacity = "multi", duration = "short", processing_time = 10 },
  { name = "Slow LH", capacity = "multi", duration = "long" },
]
[[bench]]
name = "Read"
instruments = [
  { name = "Incubator", capacity = "single", duration = "long", processing_time = { distribution = "uniform", min = 30.0, max = 50.0 } },
  { name = "Reader", capacity = "single", duration = "short", processing_time = 5 },
  { name = "Bin", capacity = "trash" },
]
"#;

fn manifest(text: &str) -> Manifest {
    lab_manifest::parse(text).expect("test manifest is valid")
}

fn lab() -> (Graph, Parameters) {
    let m = manifest(LAB);
    let mut p = Parameters::default();
    apply(&mut p, &m);
    (Graph::from_lab(&m, &p).expect("walkable"), p)
}

#[test]
fn nodes_are_the_instruments_bench_by_bench_in_file_order() {
    let (g, _) = lab();
    let got: Vec<(usize, usize, &str)> = g.nodes.iter().map(|n| (n.id, n.bench, n.name.as_deref().unwrap())).collect();
    assert_eq!(got, [(0, 0, "Hotel"), (1, 0, "Centrifuge"), (2, 0, "Slow LH"), (3, 1, "Incubator"), (4, 1, "Reader"), (5, 1, "Bin")]);
    let info = g.lab.as_ref().unwrap();
    assert_eq!((info.name.as_deref(), info.benches.as_slice()), (Some("Unit"), ["Prep".to_string(), "Read".to_string()].as_slice()));
}

#[test]
fn every_stated_class_is_exactly_the_node_traits_it_names() {
    use NodeCapacity::*;
    use NodeDuration::*;
    let want = [
        ("single", Some("short"), NodeTraits::new(SingleSample, ShortDuration)),
        ("storage", None, STORAGE_TRAITS),
        ("single", Some("long"), MEASUREMENT_TRAITS),
        ("multi", Some("short"), NodeTraits::new(MultiSample, ShortDuration)),
        ("multi", Some("long"), NodeTraits::new(MultiSample, LongDuration)),
        ("trash", None, TRASH_TRAITS),
    ];
    for (cap, dur, traits) in want {
        let dur = dur.map(|d| format!(", duration = \"{d}\"")).unwrap_or_default();
        let m = manifest(&format!("[[bench]]\nname = \"B\"\ninstruments = [{{ name = \"x\", capacity = \"{cap}\"{dur} }}]"));
        assert_eq!(traits_of(&m.benches[0].instruments[0]), traits, "{cap}{dur}");
    }
}

/// Storage is stated (`capacity = "storage"`): a lab without it is refused by name, and a
/// Single/Short instrument does not stand in for it, since it is a processing class (fails before
/// storage had its own capacity, when single/short WAS storage).
#[test]
fn a_lab_without_a_storage_instrument_is_refused_and_one_without_a_single_long_is_not() {
    let p = Parameters::default();
    let no_storage = manifest("[[bench]]\nname = \"B\"\ninstruments = [{ name = \"r\", capacity = \"single\", duration = \"long\" }]");
    assert_eq!(Graph::from_lab(&no_storage, &p).unwrap_err(), super::NO_STORAGE);
    let reader_only = manifest("[[bench]]\nname = \"B\"\ninstruments = [{ name = \"r\", capacity = \"single\", duration = \"short\" }, { name = \"b\", capacity = \"trash\" }]");
    assert!(Graph::from_lab(&reader_only, &p).unwrap_err().contains("capacity = \"storage\""));
    // Only measured work needs a Single/Long; the work decides (`labweek`, `protocol::scenario`).
    let no_reader = manifest("[[bench]]\nname = \"B\"\ninstruments = [{ name = \"h\", capacity = \"storage\" }, { name = \"l\", capacity = \"multi\", duration = \"short\" }, { name = \"b\", capacity = \"trash\" }]");
    assert!(!Graph::from_lab(&no_reader, &p).expect("storage and trash are enough to build").measures());
}

#[test]
fn a_declared_time_is_drawn_and_an_omitted_one_is_its_bins() {
    let (g, p) = lab();
    let mut rng = StdRng::seed_from_u64(1);
    assert_eq!(g.sample_duration(1, &p, &mut rng), 10.0, "fixed is fixed");
    let incubation = g.sample_duration(3, &p, &mut rng);
    assert!((30.0..50.0).contains(&incubation), "{incubation}");
    assert_eq!(g.nodes[2].processing.as_ref().unwrap().mean(), p.multi_long_time.mean(), "Slow LH is its bin");
    assert_eq!(g.sample_duration(5, &p, &mut rng), 1.0, "trash defaults to the bin's fixed minute");
    assert_eq!(g.lab.as_ref().unwrap().defaulted, [2], "the Bin's fixed minute is not the parameters'");
}

/// The regression guard for every recorded baseline: on a statistical graph a draw by node
/// is the draw by traits it replaced, value for value and rng step for rng step.
#[test]
fn a_statistical_graph_draws_exactly_what_its_bins_drew() {
    let p = Parameters::default();
    let g = Graph::build(&p);
    let (mut by_node, mut by_traits) = (StdRng::seed_from_u64(9), StdRng::seed_from_u64(9));
    for n in &g.nodes {
        let a = g.sample_duration(n.id, &p, &mut by_node);
        let b = n.traits.sample_processing_time(&p, &mut by_traits);
        assert_eq!(a.to_bits(), b.to_bits(), "node {}", n.id);
    }
    assert_eq!(rand::Rng::r#gen::<u64>(&mut by_node), rand::Rng::r#gen::<u64>(&mut by_traits), "rng streams diverged");
}

#[test]
fn transit_and_scale_land_on_the_parameters_and_the_edges() {
    let (g, p) = lab();
    assert_eq!((p.i2i_time, p.b2b_time, p.bpa_num, p.ipb_num), (0.25, 7.0, 2, 3));
    assert_eq!(g.edge_weight(0, 2), 0.25, "same bench");
    assert_eq!(g.edge_weight(0, 4), 7.0, "across benches");
}

#[test]
fn an_unstated_transit_keeps_the_parameters_own() {
    let m = manifest("[[bench]]\nname = \"B\"\ninstruments = [{ name = \"h\", capacity = \"storage\" }]");
    let mut p = Parameters { i2i_time: 1.5, b2b_time: 4.0, ..Default::default() };
    apply(&mut p, &m);
    assert_eq!((p.i2i_time, p.b2b_time), (1.5, 4.0));
}

#[test]
fn every_distribution_keeps_its_mean_across_the_conversion() {
    use lab_manifest::Distribution as D;
    for t in [
        Timing::Fixed(3.0),
        Timing::Distribution(D::Normal { mean: 12.0, std_dev: 2.0 }),
        Timing::Distribution(D::Uniform { min: 2.0, max: 6.0 }),
        Timing::Distribution(D::LogNormal { mu: 1.0, sigma: 0.5 }),
        Timing::Distribution(D::Exponential { mean: 8.0 }),
        Timing::Distribution(D::Gamma { shape: 3.0, scale: 2.0 }),
        Timing::Distribution(D::Beta { alpha: 2.0, beta: 6.0, min: 1.0, max: 9.0 }),
    ] {
        assert!((distribution(&t).mean() - t.mean()).abs() < 1e-9, "{t:?}");
    }
}

/// `[[zone]] copies = 2` builds the zone's bench twice, in place, each copy's bench and
/// instruments suffixed with its number and marked with it; the bench in no zone is built once.
/// A table of one copy builds the graph of no table at all.
#[test]
fn a_zone_with_copies_is_built_once_per_copy_in_place() {
    let cell = LAB.replace("[[bench]]\nname = \"Prep\"", "[[zone]]\nname = \"cell\"\ncopies = 2\n[[bench]]\nname = \"Prep\"\nzone = \"cell\"");
    let g = Graph::from_lab(&manifest(&cell), &Parameters::default()).expect("walkable");
    let got: Vec<(usize, &str, Option<u16>)> = g.nodes.iter().map(|n| (n.bench, n.name.as_deref().unwrap(), n.ops.copy)).collect();
    assert_eq!(got.len(), 9);
    assert_eq!(&got[..4], [(0, "Hotel 1", Some(1)), (0, "Centrifuge 1", Some(1)), (0, "Slow LH 1", Some(1)), (1, "Hotel 2", Some(2))]);
    assert_eq!((got[5], got[6]), ((1, "Slow LH 2", Some(2)), (2, "Incubator", None)));
    assert_eq!(g.lab.as_ref().unwrap().benches, ["Prep 1", "Prep 2", "Read"]);
    assert_eq!(g.nodes.iter().filter(|n| n.ops.zone.as_deref() == Some("cell")).count(), 6);
    let one = manifest(&cell.replace("copies = 2\n", ""));
    let plain = manifest(&cell.replace("[[zone]]\nname = \"cell\"\ncopies = 2\n", ""));
    let json = |m: &Manifest| serde_json::to_string(&Graph::from_lab(m, &Parameters::default()).unwrap().nodes).unwrap();
    assert_eq!(json(&one), json(&plain));
}

const ARM_AND_TECH: &str = "[[carrier]]\nname = \"Arm\"\nkind = \"robot\"\ncount = 1\nbenches = [\"Prep\"]\n[[carrier]]\nname = \"Tech\"\nkind = \"person\"\ncount = 2\nhours = \"08:00-18:00\"\n";

/// `LAB` (or `text`) with an arm on the Prep bench, two people for the whole lab on a day
/// shift, and no room beside the reader.
fn carried(text: &str) -> Graph {
    let text = format!("{ARM_AND_TECH}{}", text.replace("processing_time = 5 }", "processing_time = 5, stack = 0 }"));
    Graph::from_lab(&manifest(&text), &Parameters::default()).expect("walkable")
}

/// Carriers and stacks change nothing else about the graph, and a lab that states neither
/// builds the graph it did before they existed: no carrier, no stack, neither in its JSON.
#[test]
fn a_lab_without_carriers_or_stacks_builds_the_same_graph() {
    let plain = Graph::from_lab(&manifest(LAB), &Parameters::default()).expect("walkable");
    assert!(plain.lab.as_ref().unwrap().carriers.is_empty());
    assert!(plain.nodes.iter().all(|n| n.ops.stack.is_none()));
    let json = serde_json::to_string(&plain).unwrap();
    assert!(!json.contains("carriers") && !json.contains("stack"), "{json}");
    let mut with = carried(LAB);
    assert_eq!(with.nodes[4].ops.stack, Some(0));
    with.nodes.iter_mut().for_each(|n| n.ops.stack = None);
    assert_eq!(serde_json::to_string(&with.nodes).unwrap(), serde_json::to_string(&plain.nodes).unwrap());
}

/// Each kind reaches the graph with its units, the built benches it serves and its shift; a
/// carrier that serves a zone's bench serves every copy of it.
#[test]
fn carrier_kinds_reach_the_graph_with_their_benches_and_hours() {
    let g = carried(LAB);
    let pools = &g.lab.as_ref().unwrap().carriers;
    let got: Vec<_> = pools.iter().map(|c| (c.name.as_str(), c.kind, c.count, c.benches.clone())).collect();
    assert_eq!(got, [("Arm", lab_manifest::CarrierKind::Robot, 1, Some(vec![0])), ("Tech", lab_manifest::CarrierKind::Person, 2, None)]);
    assert!(pools[0].serves(0) && !pools[0].serves(1) && pools[1].serves(1));
    let shift = pools[1].hours.expect("a shift");
    assert!(shift.is_open(9.0 * 60.0) && !shift.is_open(20.0 * 60.0) && pools[0].hours.is_none());
    let cell = LAB.replace("[[bench]]\nname = \"Prep\"", "[[zone]]\nname = \"cell\"\ncopies = 2\n[[bench]]\nname = \"Prep\"\nzone = \"cell\"");
    assert_eq!(carried(&cell).lab.as_ref().unwrap().carriers[0].benches, Some(vec![0, 1]));
}


/// A hotel reaches the graph with its slots and its arm's minutes, 0.5 when the file states none.
#[test]
fn a_hotel_reaches_the_graph_with_its_arm() {
    let hotel = |more: &str| carried(&LAB.replace("processing_time = 5 }", &format!("processing_time = 5, hotel = 3{more} }}")).replace(", stack = 0", ""));
    assert_eq!(hotel("").nodes[4].ops.hotel, Some(crate::graph::Hotel { slots: 3, arm: 0.5 }));
    assert_eq!(hotel(", hotel_arm = 2.0").nodes[4].ops.hotel, Some(crate::graph::Hotel { slots: 3, arm: 2.0 }));
    assert_eq!(hotel("").nodes[4].ops.stack, None);
}
