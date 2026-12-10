use super::*;
use std::str::FromStr;

/// Every size with the layout the benchmark harness harmonizes on.
const SIZES: [(FacilitySize, &str, usize, usize, usize); 3] = [
    (FacilitySize::Small, "small", 3, 6, 30),
    (FacilitySize::Medium, "medium", 10, 10, 50),
    (FacilitySize::Large, "large", 12, 18, 100),
];

#[test]
fn every_size_reports_its_own_benches_instruments_and_capacity() {
    for (size, _, bpa, ipb, cap) in SIZES {
        assert_eq!(size.bpa_num(), bpa, "{size:?} benches");
        assert_eq!(size.ipb_num(), ipb, "{size:?} instruments per bench");
        assert_eq!(size.storage_capacity(), cap, "{size:?} capacity");
    }
}

#[test]
fn the_instrument_total_is_exactly_benches_times_instruments_per_bench() {
    for (size, _, bpa, ipb, _) in SIZES {
        assert_eq!(size.total_instruments(), bpa * ipb, "{size:?}");
    }
    assert_eq!(FacilitySize::Small.total_instruments(), 18);
    assert_eq!(FacilitySize::Medium.total_instruments(), 100);
    assert_eq!(FacilitySize::Large.total_instruments(), 216);
}

#[test]
fn the_sizes_are_strictly_ordered_by_instrument_count_and_capacity() {
    let counts: Vec<usize> = SIZES.iter().map(|s| s.0.total_instruments()).collect();
    let caps: Vec<usize> = SIZES.iter().map(|s| s.0.storage_capacity()).collect();
    assert!(counts.windows(2).all(|w| w[0] < w[1]), "{counts:?}");
    assert!(caps.windows(2).all(|w| w[0] < w[1]), "{caps:?}");
}

#[test]
fn a_name_round_trips_back_to_the_same_size() {
    for (size, name, _, _, _) in SIZES {
        assert_eq!(size.name(), name, "{size:?}");
        assert_eq!(FacilitySize::from_str(size.name()), Ok(size), "{name}");
    }
}

#[test]
fn parsing_is_case_insensitive_across_every_size() {
    for (size, name, _, _, _) in SIZES {
        for variant in [name.to_uppercase(), capitalize(name), name.to_string()] {
            assert_eq!(FacilitySize::from_str(&variant), Ok(size), "{variant}");
        }
    }
}

fn capitalize(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[test]
fn an_unknown_name_names_the_three_valid_choices_in_its_error() {
    for bad in ["", "  ", "tiny", "huge", "s", "small ", "3"] {
        let err = FacilitySize::from_str(bad).expect_err(bad);
        assert!(err.contains("small, medium, or large"), "{bad:?}: {err}");
    }
}

#[test]
fn the_three_sizes_are_distinct_values() {
    for (i, (a, _, _, _, _)) in SIZES.iter().enumerate() {
        for (b, _, _, _, _) in &SIZES[i + 1..] {
            assert_ne!(a, b, "{a:?} and {b:?} must differ");
        }
    }
    assert_eq!(FacilitySize::Medium, FacilitySize::Medium, "Eq is reflexive");
}
