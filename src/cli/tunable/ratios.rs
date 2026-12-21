use super::Tunable;
use simlab::parameters::{Parameters, SINGLE_SHORT_SHARE};

/// The share trash is held at while another class's share is set.
const TRASH: f64 = 0.05;

/// Set one class's share of the random layout to `value`, distributing the remainder evenly across
/// storage and the processing classes the layout always holds (trash held at 0.05). Single/Short
/// keeps no share unless it is the one set, so setting any other class lays out what it did
/// before Single/Short had a share.
fn apply_node_ratio(p: &mut Parameters, value: f64, idx: usize) {
    let others = if idx == SINGLE_SHORT_SHARE { 4.0 } else { 3.0 };
    let mut ratios = [(1.0 - value - TRASH) / others; 6];
    ratios[SINGLE_SHORT_SHARE] = 0.0;
    ratios[idx] = value;
    ratios[4] = TRASH;
    p.node_type_ratios = ratios;
}

macro_rules! node_ratio {
    ($ty:ident, $idx:expr, $name:literal, $desc:literal) => {
        pub struct $ty;
        impl Tunable for $ty {
            fn name(&self) -> &'static str { $name }
            fn describe(&self) -> &'static str { $desc }
            fn apply(&self, p: &mut Parameters, value: f64) {
                apply_node_ratio(p, value, $idx);
            }
        }
    };
}

node_ratio!(Storage, 0, "storage", "ratio of storage nodes");
node_ratio!(SingleLong, 1, "single_long", "ratio of Single/Long nodes");
node_ratio!(MultiShort, 2, "multi_short", "ratio of Multi/Short nodes");
node_ratio!(MultiLong, 3, "multi_long", "ratio of Multi/Long nodes");
node_ratio!(SingleShort, SINGLE_SHORT_SHARE, "single_short", "ratio of Single/Short nodes");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_sets_slot_zero() {
        let mut p = Parameters::default();
        Storage.apply(&mut p, 0.4);
        assert_eq!(p.node_type_ratios[0], 0.4);
        assert_eq!(p.node_type_ratios[4], 0.05);
        assert_eq!(p.node_type_ratios[SINGLE_SHORT_SHARE], 0.0);
    }

    #[test]
    fn multi_long_sets_slot_three() {
        let mut p = Parameters::default();
        MultiLong.apply(&mut p, 0.3);
        assert_eq!(p.node_type_ratios[3], 0.3);
    }

    /// `single_short` set the storage share while storage stood in the Single/Short slot; it now
    /// sets Single/Short's own, and storage shares the remainder with the processing classes.
    #[test]
    fn single_short_sets_its_own_share_not_storage() {
        let mut p = Parameters::default();
        SingleShort.apply(&mut p, 0.15);
        let want = [0.2, 0.2, 0.2, 0.2, 0.05, 0.15];
        assert!(p.node_type_ratios.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-12), "{:?}", p.node_type_ratios);
        assert!(p.node_types().contains(&simlab::graph::SINGLE_SHORT_TRAITS));
    }

    #[test]
    fn ratios_sum_to_one() {
        for t in [&Storage as &dyn Tunable, &SingleShort] {
            let mut p = Parameters::default();
            t.apply(&mut p, 0.4);
            let sum: f64 = p.node_type_ratios.iter().sum();
            assert!((sum - 1.0).abs() < 1e-9, "{}", t.name());
        }
    }
}
