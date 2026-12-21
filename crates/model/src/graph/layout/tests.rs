use super::*;
use crate::graph::{SINGLE_SHORT_TRAITS, default_node_types};

fn params() -> Parameters {
    Parameters::default()
}

#[test]
fn counts_always_sum_to_the_instruments_per_bench() {
    let p = params();
    let n = p.node_types().len();
    for ipb in [1usize, 4, 7, 12] {
        for bench in 0..n {
            for balance in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let c = trait_counts(ipb, balance, bench, n, &p.node_type_ratios);
                assert_eq!(c.iter().sum::<usize>(), ipb, "ipb {ipb} bench {bench} bal {balance}");
            }
        }
    }
}

#[test]
fn full_balance_gives_the_bench_a_single_type() {
    let p = params();
    let n = p.node_types().len();
    for bench in 0..n {
        let c = trait_counts(8, 1.0, bench, n, &p.node_type_ratios);
        assert_eq!(c[bench % n], 8, "bench {bench} must specialize on its own type");
        assert_eq!(c.iter().filter(|&&x| x > 0).count(), 1);
    }
}

#[test]
fn zero_balance_spreads_by_ratio_not_by_bench() {
    let p = params();
    let n = p.node_types().len();
    let first = trait_counts(12, 0.0, 0, n, &p.node_type_ratios);
    for bench in 1..n {
        assert_eq!(trait_counts(12, 0.0, bench, n, &p.node_type_ratios), first);
    }
    assert!(first.iter().filter(|&&x| x > 0).count() > 1, "{first:?} must mix");
}

/// The rounding fix-up: a surplus lands on the biggest bucket, a deficit drains only
/// non-empty buckets (never below zero), and an exact vector is left alone.
#[test]
fn adjusting_bench_counts_reaches_the_target_sum_without_going_negative() {
    for (start, target, want) in [(vec![3, 1, 0], 6, vec![5, 1, 0]), (vec![4, 1, 0], 2, vec![1, 1, 0]), (vec![2, 2, 1], 5, vec![2, 2, 1])] {
        let mut counts = start.clone();
        adjust_bench_counts_to_sum(&mut counts, target);
        assert_eq!(counts, want, "{start:?} -> {target}");
    }
}

#[test]
fn edge_weight_is_i2i_inside_a_bench_and_b2b_across() {
    let p = Parameters { i2i_time: 1.5, b2b_time: 9.0, ..params() };
    let traits = p.node_types()[0];
    let a = Node::new(0, 0, traits);
    let b = Node::new(1, 0, traits);
    let c = Node::new(2, 1, traits);
    assert_eq!(edge_weight(&a, &b, &p), 1.5);
    assert_eq!(edge_weight(&a, &c, &p), 9.0);
    assert_eq!(edge_weight(&a, &a, &p), 1.5, "self edge counts as same bench");
}

#[test]
fn simple_nodes_is_one_node_per_type_all_on_bench_zero() {
    let p = params();
    let nodes = simple_nodes(&p);
    assert_eq!(nodes.len(), default_node_types().len());
    assert!(nodes.iter().all(|n| n.bench == 0));
    let ids: Vec<usize> = nodes.iter().map(|n| n.id).collect();
    assert_eq!(ids, (0..nodes.len()).collect::<Vec<_>>());
    let reader = Parameters { node_type_ratios: [0.2, 0.2, 0.2, 0.2, 0.1, 0.1], ..params() };
    let with = simple_nodes(&reader);
    assert_eq!((with.len(), with[5].traits), (6, SINGLE_SHORT_TRAITS), "a Single/Short share adds one, after the five");
}

#[test]
fn every_position_in_a_bench_gets_a_trait_the_bench_offers() {
    let p = params();
    let types = p.node_types();
    for pos in 0..p.ipb_num {
        let assigned = assign_traits(pos, &p, 0, &types);
        assert!(types.contains(&assigned), "pos {pos} got a trait outside the set");
    }
}

fn bin(id: usize) -> Node {
    Node::new(id, 0, TRASH_TRAITS)
}

fn held(nodes: &[Node], traits: NodeTraits) -> usize {
    nodes.iter().filter(|n| n.traits == traits).count()
}

#[test]
fn a_facility_of_bins_gains_one_storage_and_one_measurement() {
    let mut nodes: Vec<Node> = (0..4).map(bin).collect();
    ensure_essentials(&mut nodes);
    assert_eq!(held(&nodes, STORAGE_TRAITS), 1);
    assert_eq!(held(&nodes, MEASUREMENT_TRAITS), 1);
    assert_eq!(held(&nodes, TRASH_TRAITS), 2, "only what was needed is converted");
}

#[test]
fn the_smallest_repairable_facility_is_two_instruments() {
    let mut nodes: Vec<Node> = (0..2).map(bin).collect();
    ensure_essentials(&mut nodes);
    assert_eq!(held(&nodes, STORAGE_TRAITS), 1);
    assert_eq!(held(&nodes, MEASUREMENT_TRAITS), 1, "the second must not steal the first");
}

#[test]
fn a_facility_that_already_walks_is_left_untouched() {
    let p = params();
    let before = super::super::Graph::build(&p).nodes;
    let mut after = before.clone();
    ensure_essentials(&mut after);
    assert_eq!(before.len(), after.len());
    assert!(before.iter().zip(&after).all(|(a, b)| a.traits == b.traits), "silent reshuffle");
}

#[test]
fn a_bin_is_converted_before_a_working_instrument() {
    let mut nodes = vec![
        Node::new(0, 0, STORAGE_TRAITS),
        Node::new(1, 0, STORAGE_TRAITS),
        bin(2),
    ];
    ensure_essentials(&mut nodes);
    assert_eq!(nodes[2].traits, MEASUREMENT_TRAITS, "the bin was the spare");
    assert_eq!(held(&nodes, STORAGE_TRAITS), 2, "no working instrument was taken");
}

#[test]
#[should_panic(expected = "cannot hold both storage and measurement")]
fn one_instrument_cannot_hold_two_required_types() {
    ensure_essentials(&mut [bin(0)]);
}

#[test]
fn a_position_past_the_bench_falls_back_to_the_last_type() {
    let p = params();
    let types = p.node_types();
    let last = types[types.len() - 1];
    assert_eq!(assign_traits(p.ipb_num + 99, &p, 0, &types), last);
}
