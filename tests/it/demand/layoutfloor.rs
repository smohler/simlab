//! S-120: the two doors that build `Parameters` in memory and never see S-118's
//! `from_file` validation — `cli/tunable/counts.rs` (`--sweep ipb_num:1:10`,
//! `--sensitivity`) and the web sliders (`web/apps/render/state.ts:106`).
//!
//! Both could hand `Graph::build` an `ipb_num` below the number of types the ratios
//! ask for and get `no nodes of traits` — in WASM, in a browser console. `cli/` is
//! binary-only, so what is exercised here is what both doors actually DO: set the
//! fields and simulate.
//!
//! The invariant is PER-TYPE, not "all five present". At `ipb_num` 4 with the default
//! `[0.2; 5]` ratios the counts round to 1 each = 5, over target, so the decrement
//! branch drops index 4 and the facility has NO trash can, which every front end refuses by name
//! (`labweek::check_layout`; user ruling, 2026-11-30). The layouts here that lack one discard
//! nothing (`held`), so the floor itself is still exercised.

use simlab::graph::{Graph, MEASUREMENT_TRAITS, STORAGE_TRAITS, TRASH_TRAITS};
use simlab::parameters::Parameters;

/// The range S-120's check names. 1 is the interesting end: every `ipb * 0.2` rounds
/// to zero there and `adjust_bench_counts_to_sum` used to hand the remainder to trash.
const SWEPT: std::ops::RangeInclusive<usize> = 1..=10;

fn at(bpa: usize, ipb: usize) -> Parameters {
    Parameters { bpa_num: bpa, ipb_num: ipb, total_experiments: 20, ..Default::default() }
}

fn walks(graph: &Graph) -> bool {
    [STORAGE_TRAITS, MEASUREMENT_TRAITS]
        .iter()
        .all(|&t| !graph.nodes_of_traits(t).is_empty())
}

/// `class_mix` naming the processing classes `graph` holds: the plan never looks at the facility,
/// so a sweep that shrinks it says which classes remain (a positive weight on a missing class
/// is refused by name).
fn held(graph: &Graph, params: &Parameters) -> Parameters {
    let has = |t| f64::from(u8::from(!graph.nodes_of_traits(t).is_empty()));
    let kinds = simlab::graph::DEFAULT_PROCESSING_TYPES;
    let trash_probability = if graph.has_trash() { params.trash_probability } else { 0.0 };
    Parameters { class_mix: [has(MEASUREMENT_TRAITS), has(kinds[0]), has(kinds[1]), 0.0], trash_probability, ..params.clone() }
}

fn run(params: &Parameters) -> simlab::engine::Results {
    let graph = Graph::build(params);
    let params = &held(&graph, params);
    assert!(walks(&graph), "{}x{} cannot be walked", params.bpa_num, params.ipb_num);
    let events = simlab::demand::generate(params, 7);
    let sched = simlab::scheduler::from_name(&params.scheduler_type);
    simlab::engine::run(&graph, params, &events, 7, &*sched)
}

/// The sweep completes at every point, including the ones below the five types the
/// default ratios ask for. Before S-120 this panicked all 30 schedulers at ipb 1-4.
#[test]
fn sweeping_instruments_per_bench_from_one_never_panics() {
    for ipb in SWEPT {
        let r = run(&at(10, ipb));
        assert!(r.completed > 0, "10x{ipb} completed nothing");
    }
}

/// The web path: ratios come from five sliders that live-normalize to sum 1, so a
/// user can zero the storage share outright. The facility still has to walk.
#[test]
fn a_facility_whose_sliders_asked_for_no_storage_still_walks() {
    let p = Parameters {
        node_type_ratios: [0.0, 0.0, 0.5, 0.5, 0.0, 0.0],
        ..at(4, 4)
    };
    let graph = Graph::build(&p);
    assert!(walks(&graph), "zeroing the storage ratio left an unwalkable facility");
    assert!(run(&p).completed > 0);
}

/// The 4x4 rounds to no trash can. S-120 kept it legal; the user's ruling (2026-11-30) is that a
/// lab with no trash is refused, by name, without growing or losing an instrument.
#[test]
fn the_trash_free_four_by_four_is_refused() {
    let graph = Graph::build(&at(4, 4));
    assert!(graph.nodes_of_traits(TRASH_TRAITS).is_empty(), "4x4 grew a bin");
    assert_eq!(graph.nodes.len(), 16, "the instrument count is untouched");
    let why = simlab::labweek::check_layout(&at(4, 4)).unwrap_err();
    assert!(why.contains("no trash instrument"), "{why}");
}

/// The repair never invents or drops an instrument: the count is the product, always,
/// because it is the denominator of facility utilization. A facility that had to grow a
/// slot to become walkable would report a utilization for instruments nobody deployed.
#[test]
fn the_instrument_count_is_always_the_product() {
    for bpa in SWEPT {
        for ipb in SWEPT {
            if bpa * ipb < 2 {
                continue;
            }
            let n = Graph::build(&at(bpa, ipb)).nodes.len();
            assert_eq!(n, bpa * ipb, "{bpa}x{ipb} reported {n} instruments");
        }
    }
}

/// The one facility no assignment can rescue, refused BY NAME rather than through
/// `pick_random_node`'s `no nodes of traits`. Reachable only at exactly one
/// instrument; `web/apps/render/panel/layouttab.ts` keeps the sliders above it.
#[test]
#[should_panic(expected = "cannot hold both storage and measurement")]
fn a_single_instrument_facility_is_refused_by_name() {
    Graph::build(&at(1, 1));
}
