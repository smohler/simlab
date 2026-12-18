use super::*;

fn key(exp: usize, step: u16, visit: Visit, plate: Option<u16>) -> Key {
    Key { exp, step, visit, plate }
}

/// Two instruments and storage: a retrieval, a group step, a plate step with no planned start.
fn sample() -> Timetable {
    let mut t = Timetable::new("srtf");
    t.push(0, key(1, 0, Visit::Retrieve, Some(0)), Some(0.0));
    t.push(3, key(1, 0, Visit::Process, None), Some(3.25));
    t.push(5, key(0, 2, Visit::Measure, Some(1)), None);
    t.push(3, key(0, 1, Visit::Process, Some(1)), Some(191.859_443_631_039_54));
    t.admit(1);
    t.admit(0);
    t
}

#[test]
fn a_timetable_round_trips_through_json_exactly() {
    let t = sample();
    assert_eq!(Timetable::from_json(&t.to_json()), Ok(t));
}

#[test]
fn a_timetable_round_trips_through_a_file() {
    let path = std::env::temp_dir().join(format!("simlab-timetable-{}.json", std::process::id()));
    sample().save(&path).expect("written");
    let back = Timetable::load(&path);
    std::fs::remove_file(&path).ok();
    assert_eq!(back, Ok(sample()));
}

#[test]
fn routes_and_sequences_are_one_record() {
    let t = sample();
    let routes = t.routes();
    assert_eq!(routes.len(), t.len());
    assert_eq!(routes[&key(0, 1, Visit::Process, Some(1))], 3);
    let order: Vec<Key> = t.sequence(3).iter().map(|p| p.key).collect();
    assert_eq!(order, vec![key(1, 0, Visit::Process, None), key(0, 1, Visit::Process, Some(1))]);
    assert!(t.sequence(9).is_empty());
}

#[test]
fn an_entry_routed_to_two_instruments_is_refused_by_name() {
    let mut t = sample();
    t.push(4, key(1, 0, Visit::Process, None), None);
    let err = Timetable::from_json(&t.to_json()).expect_err("refused");
    assert!(err.contains("node 3 and node 4"), "{err}");
}

#[test]
fn an_experiment_admitted_twice_is_refused() {
    let mut t = sample();
    t.admit(1);
    assert_eq!(Timetable::from_json(&t.to_json()), Err("experiment 1 is admitted twice".to_string()));
}

#[test]
fn a_file_that_is_not_a_timetable_says_so() {
    let err = Timetable::from_json("{\"sequences\": 3}").expect_err("refused");
    assert!(err.starts_with("not a timetable:"), "{err}");
}

#[test]
fn only_storage_visits_are_pinned() {
    let pinned: Vec<Visit> = [Visit::Retrieve, Visit::Process, Visit::Measure, Visit::Park, Visit::Return].into_iter().filter(|v| v.pinned()).collect();
    assert_eq!(pinned, vec![Visit::Retrieve, Visit::Park, Visit::Return]);
}
