//! Issue #62: a file cannot ask for a run larger than a run can hold. Each test failed before
//! the fix: the plate count had no ceiling, the visit count was never summed, and the repeat
//! product was unchecked (an overflow panic in a debug build, a wrap in a release one).

use super::*;

/// One experiment of `samples` plates and one liquid step on plate 0, with `extra` fields.
fn plates(samples: usize, extra: &str) -> String {
    format!(r#"{{"experiments":[{{"samples":{samples}{extra},"steps":[{{"kind":"liquid","samples":[0],"deps":[]}}]}}]}}"#)
}

#[test]
fn a_plate_count_past_the_ceiling_is_refused_by_name() {
    let e = err(&plates(crate::parameters::MOST_PLATES + 1, ""));
    assert!(e.contains("samples") && e.contains("the most is"), "{e}");
}

/// A thousand counted copies of 10 000 plates is ten million plates, past the visit ceiling.
#[test]
fn a_file_whose_plate_visits_pass_the_ceiling_is_refused_by_name() {
    let e = err(&plates(10_000, r#","count":1001"#));
    assert!(e.contains("plate-visits") && e.contains("the most is"), "{e}");
}

/// `steps.len() * times` past `usize::MAX` is refused, not wrapped under the ceiling: two steps
/// repeated `usize::MAX / 2 + 1` times wrap to 0 steps.
#[test]
fn a_repeat_whose_product_overflows_is_refused() {
    let text = format!(r#"{{"experiments":[{{"samples":1,"repeat":{{"every":60,"times":{}}},"steps":[
        {{"kind":"liquid","samples":[0],"deps":[]}},{{"kind":"liquid","samples":[0],"deps":[0]}}]}}]}}"#, usize::MAX / 2 + 1);
    let p = parse(&text).unwrap().experiments.remove(0);
    let e = super::super::repeat::expand(p.steps, p.repeat).unwrap_err();
    assert!(e.contains("repeat makes too many steps"), "{e}");
}

/// A file replaces the generated work, so the settings it replaces cannot refuse it: before the
/// review fix a random-layout file run went through `validate` and a declared-lab one through
/// `check_sizes`, and both refused this file over `samples_max`, which the run never reads.
#[test]
fn a_file_run_is_not_refused_over_the_work_it_replaces() {
    use crate::parameters::{MOST_EXPERIMENTS, MOST_PLATES};
    let mut params = Parameters { samples_max: MOST_PLATES + 1, total_experiments: MOST_EXPERIMENTS + 1, ..Parameters::default() };
    assert!(params.validate().is_err(), "precondition: the settings alone are past the ceilings");
    let lab = lab_manifest::parse(LAB).expect("a valid lab");
    for on in [None, Some(&lab)] {
        let (_, events) = scenario(&mut params, &plates(1, ""), on, 7).expect("the file's own work is small");
        assert_eq!(events.len(), 1);
    }
}

/// One instrument of each class the file and the plan need.
const LAB: &str = r#"
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "single", duration = "short", processing_time = 1 },
  { name = "Shaker", capacity = "multi", duration = "short", processing_time = 5 },
  { name = "Reader", capacity = "single", duration = "long", processing_time = 5 },
  { name = "Bin", capacity = "trash" },
]
"#;
