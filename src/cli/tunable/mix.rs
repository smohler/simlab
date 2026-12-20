use super::Tunable;
use simlab::parameters::Parameters;

/// One class weight of `Parameters::class_mix`, so `--sweep` can vary the WORK a lab is asked
/// to do (a weight of 0 asks for none of that class). A weight that is not a non-negative
/// finite number is not applied as a nonsense mix: it is clamped to 0 with a stderr note, and an all-zero mix is
/// then refused by `Parameters::validate` on the routes that call it.
macro_rules! class_weight {
    ($ty:ident, $idx:literal, $name:literal, $desc:literal) => {
        pub struct $ty;
        impl Tunable for $ty {
            fn name(&self) -> &'static str { $name }
            fn describe(&self) -> &'static str { $desc }
            fn apply(&self, p: &mut Parameters, value: f64) {
                if !value.is_finite() || value < 0.0 {
                    eprintln!("Note: {} = {value} is not a weight; using 0", $name);
                }
                p.class_mix[$idx] = if value.is_finite() { value.max(0.0) } else { 0.0 };
            }
        }
    };
}

class_weight!(MixSingleLong, 0, "mix_single_long", "weight of Single/Long steps in the work");
class_weight!(MixMultiShort, 1, "mix_multi_short", "weight of Multi/Short steps in the work");
class_weight!(MixMultiLong, 2, "mix_multi_long", "weight of Multi/Long steps in the work");
class_weight!(MixSingleShort, 3, "mix_single_short", "weight of Single/Short steps in the work");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_weight_sets_its_own_slot() {
        let mut p = Parameters::default();
        MixSingleLong.apply(&mut p, 3.0);
        MixMultiShort.apply(&mut p, 0.0);
        MixMultiLong.apply(&mut p, 0.5);
        MixSingleShort.apply(&mut p, 2.0);
        assert_eq!(p.class_mix, [3.0, 0.0, 0.5, 2.0]);
    }

    #[test]
    fn a_negative_or_non_finite_weight_becomes_zero() {
        let mut p = Parameters::default();
        MixMultiLong.apply(&mut p, -2.0);
        MixSingleLong.apply(&mut p, f64::NAN);
        assert_eq!((p.class_mix[0], p.class_mix[2]), (0.0, 0.0));
    }
}
