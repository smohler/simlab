use super::Tunable;
use simlab::parameters::Parameters;

/// Set one node-type ratio to `value`, distributing the remainder evenly
/// across the other three processing types (trash held at 0.05).
fn apply_node_ratio(p: &mut Parameters, value: f64, idx: usize) {
    let mut ratios = [(1.0 - value - 0.05) / 3.0; 5];
    ratios[idx] = value;
    ratios[4] = 0.05;
    p.node_type_ratios = ratios;
}

macro_rules! node_ratio {
    ($ty:ident, $idx:literal, $name:literal, $desc:literal) => {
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

node_ratio!(SingleShort, 0, "single_short", "ratio of Single/Short nodes");
node_ratio!(SingleLong, 1, "single_long", "ratio of Single/Long nodes");
node_ratio!(MultiShort, 2, "multi_short", "ratio of Multi/Short nodes");
node_ratio!(MultiLong, 3, "multi_long", "ratio of Multi/Long nodes");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_short_sets_slot_zero() {
        let mut p = Parameters::default();
        SingleShort.apply(&mut p, 0.4);
        assert_eq!(p.node_type_ratios[0], 0.4);
        assert_eq!(p.node_type_ratios[4], 0.05);
    }

    #[test]
    fn multi_long_sets_slot_three() {
        let mut p = Parameters::default();
        MultiLong.apply(&mut p, 0.3);
        assert_eq!(p.node_type_ratios[3], 0.3);
    }

    #[test]
    fn ratios_sum_to_one() {
        let mut p = Parameters::default();
        SingleShort.apply(&mut p, 0.4);
        let sum: f64 = p.node_type_ratios.iter().sum();
        assert!((sum - 1.0).abs() < 1e-9);
    }
}
