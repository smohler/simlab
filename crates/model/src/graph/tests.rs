use super::*;
use crate::parameters::Parameters;

#[test]
fn build_creates_correct_node_count() {
    let p = Parameters::default();
    let g = Graph::build(&p);
    assert_eq!(g.nodes.len(), p.bpa_num * p.ipb_num);
}

#[test]
fn all_node_traits_present() {
    let g = Graph::build(&Parameters::default());
    let node_types = Parameters::default().node_types();
    for traits in node_types {
        assert!(!g.nodes_of_traits(traits).is_empty());
    }
}

/// S-118: the smallest facility `from_file` accepts — one slot per requested type — must
/// still hold every one of them. It used to hold five trash cans at 2x2 and panic in the
/// scheduler, because the rounding deficit was handed to `max_by_key`, which keeps the LAST
/// maximum on an all-equal key.
#[test]
fn the_smallest_legal_facility_still_has_every_node_type() {
    let p = Parameters { bpa_num: 1, ipb_num: default_node_types().len(), ..Default::default() };
    let g = Graph::build(&p);
    for traits in p.node_types() {
        assert!(
            !g.nodes_of_traits(traits).is_empty(),
            "{} is missing from a {}-instrument bench",
            traits.display_name(),
            p.ipb_num
        );
    }
}

/// `dist_balance` interpolates: the more specialized the facility, the more of bench 0
/// is its primary type, monotonically (the endpoints 0.0 and 1.0 are pinned on
/// `trait_counts` in `layout/tests.rs`; edge weights on `edge_weight` there).
#[test]
fn dist_balance_concentrates_a_bench_on_its_primary_type_monotonically() {
    let primary = Parameters::default().node_types()[0];
    let on_bench_0 = |dist_balance: f64| {
        let g = Graph::build(&Parameters { dist_balance, ..Default::default() });
        g.nodes.iter().filter(|n| n.bench == 0 && n.traits == primary).count()
    };
    let (lo, mid, hi) = (on_bench_0(0.1), on_bench_0(0.5), on_bench_0(0.9));
    assert!(lo <= mid && mid < hi, "{lo} / {mid} / {hi}");
    let p = Parameters::default();
    assert!(mid > p.ipb_num / p.node_types().len(), "0.5 is biased toward the primary");
}

#[test]
fn node_type_ratios_affect_distribution() {
    let p = Parameters {
        bpa_num: 10,
        ipb_num: 10,
        node_type_ratios: [0.4, 0.2, 0.2, 0.1, 0.1, 0.0],
        ..Default::default()
    };
    let g = Graph::build(&p);
    let node_types = p.node_types();

    // Count nodes of each type across ALL benches
    let counts: Vec<usize> = node_types.iter()
        .map(|&traits| g.nodes_of_traits(traits).len())
        .collect();

    // With 100 total instruments and ratios [0.4, 0.2, 0.2, 0.1, 0.1]
    // Expected: [40, 20, 20, 10, 10] (approximately, may vary by ±2 due to rounding)
    assert!((counts[0] as i32 - 40).abs() <= 2, "Expected ~40 Storage, got {}", counts[0]);
    assert!((counts[1] as i32 - 20).abs() <= 2, "Expected ~20 Single/Long, got {}", counts[1]);
    assert!((counts[2] as i32 - 20).abs() <= 2, "Expected ~20 Multi/Short, got {}", counts[2]);
    assert!((counts[3] as i32 - 10).abs() <= 2, "Expected ~10 Multi/Long, got {}", counts[3]);
    assert!((counts[4] as i32 - 10).abs() <= 2, "Expected ~10 Trash, got {}", counts[4]);

    // Total should still be 100
    assert_eq!(counts.iter().sum::<usize>(), 100);
}

/// Single/Short is the sixth share: given one, the random layout holds that share of Single/Short
/// processing instruments (10 of 100 here), apart from storage, which keeps its own; given none,
/// it holds none and lays out exactly the five-class facility, at any spread.
#[test]
fn a_single_short_share_lays_out_single_short_instruments_apart_from_storage() {
    let p = Parameters { bpa_num: 10, ipb_num: 10, node_type_ratios: [0.3, 0.2, 0.2, 0.1, 0.1, 0.1], ..Default::default() };
    let g = Graph::build(&p);
    assert_eq!(g.nodes_of_traits(SINGLE_SHORT_TRAITS).len(), 10);
    assert_eq!(g.nodes_of_traits(STORAGE_TRAITS).len(), 30);
    assert_eq!(p.node_types().last(), Some(&SINGLE_SHORT_TRAITS));
    for dist_balance in [0.0, 0.5, 1.0] {
        let none = Graph::build(&Parameters { dist_balance, ..Default::default() });
        assert!(none.nodes_of_traits(SINGLE_SHORT_TRAITS).is_empty(), "spread {dist_balance}");
    }
    assert_eq!(Parameters::default().node_types(), default_node_types());
}

/// Storage and trash, which work on no plate, are named by their role alone, the four processing
/// classes as capacity x duration; and each of the four is a processing instrument, Single/Long
/// included, since whether its visit measures is the route's to say.
#[test]
fn classes_are_named_and_given_roles_consistently() {
    let names: Vec<String> = every_class().iter().map(|t| t.display_name()).collect();
    assert_eq!(names, ["Storage", "Single/Short", "Single/Long", "Multi/Short", "Multi/Long", "Trash"]);
    let roles: Vec<NodeRole> = every_class().iter().map(|t| t.role()).collect();
    use NodeRole::{Processing, Storage, Trash};
    assert_eq!(roles, [Storage, Processing, Processing, Processing, Processing, Trash]);
}
