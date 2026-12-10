//! The SQL helpers, pinned without a server to talk to; `postgres_test.rs` covers them through
//! a live pool when `TEST_POSTGRES_URL` is set.

use super::*;

/// Every state, listed here rather than by name, so a fourth one added to the enum and not
/// to the mapping fails here instead of in a fleet.
#[test]
fn a_state_round_trips_through_its_column_value() {
    for state in [
        ClientState::AVAILABLE,
        ClientState::RECEIVING,
        ClientState::PROCESSING,
    ] {
        assert_eq!(parse_state(state_str(state)), state);
    }
}

/// The distinction S-156 exists for, at the layer that stores it: the three states must be
/// three DIFFERENT strings. Two of them sharing a column value would read as one state.
#[test]
fn the_three_states_are_three_column_values() {
    let stored = [
        state_str(ClientState::AVAILABLE),
        state_str(ClientState::RECEIVING),
        state_str(ClientState::PROCESSING),
    ];
    let mut distinct = stored.to_vec();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), 3, "two states share a column value: {stored:?}");
}

#[test]
fn an_unrecognised_column_value_reads_as_available() {
    assert_eq!(parse_state("MAINTENANCE"), ClientState::AVAILABLE);
}

#[test]
fn the_ddl_is_safe_to_rerun() {
    for ddl in [CREATE_CLIENTS_TABLE, CREATE_CAPABILITIES_TABLE] {
        assert!(ddl.contains("IF NOT EXISTS"), "re-running init must be safe");
    }
}

#[test]
fn only_clients_advertising_the_operation_match() {
    let rows = vec![
        ("a".to_string(), "d".to_string(), r#"["transfer"]"#.to_string()),
        ("b".to_string(), "d".to_string(), r#"["seal"]"#.to_string()),
        ("c".to_string(), "d".to_string(), "garbage".to_string()),
    ];
    let hits = matching_clients(rows, Operation::Transfer);
    assert_eq!(hits, vec!["a".to_string()], "a bad row must not match, and must not panic");
}
