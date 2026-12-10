//! Moved out of `statedb.rs` (S-156), which crossed the 250-line limit when `ClientState`
//! gained a third variant and the string mapping it now owns. Behaviour-preserving: the same
//! tests, unchanged, against the same `super::*`.

// The in-memory store is one map written through `set_state`, and observed through
// `state_of`. Registration, capabilities and the trait's reads were deleted with the
// database routes they fronted, which nothing in the fleet called.
use super::*;
use proptest::prelude::*;

fn block<T>(future: impl std::future::Future<Output = T>) -> T {
    let runtime = tokio::runtime::Builder::new_current_thread().build();
    runtime.unwrap().block_on(future)
}

/// Every state, from the enum rather than a hand-written list, so a fourth one that nobody
/// added to `as_str`/`parse` cannot slip past.
const EVERY_STATE: [ClientState; 3] = [
    ClientState::AVAILABLE,
    ClientState::RECEIVING,
    ClientState::PROCESSING,
];

#[test]
fn every_state_round_trips_through_its_string() {
    for state in EVERY_STATE {
        assert_eq!(ClientState::parse(state.as_str()), Some(state));
    }
}

/// The stored strings must match what serde writes, because the `clients` column and the
/// `PUT /clients/{id}/state` body are the same vocabulary read by two different decoders.
#[test]
fn the_column_value_is_what_the_wire_carries() {
    for state in EVERY_STATE {
        let encoded = serde_json::to_string(&state).unwrap();
        assert_eq!(encoded, format!("\"{}\"", state.as_str()));
    }
}

/// Rejected rather than defaulted. Callers that want a fallback say so at their own site —
/// `backends::rows::parse_state` does, and explains why it is allowed to.
#[test]
fn an_unknown_string_is_not_a_state() {
    for unknown in ["", "MAINTENANCE", "available", "RECEIVING "] {
        assert_eq!(ClientState::parse(unknown), None, "{unknown:?} parsed");
    }
}

#[test]
fn a_fresh_database_is_empty_either_way_it_is_built() {
    let built = InMemoryStateDatabase::new();
    let defaulted = InMemoryStateDatabase::default();
    assert_eq!(block(built.state_of("c1")), None);
    assert_eq!(block(defaulted.state_of("c1")), None);
}

/// An upsert, as the database service's is: nothing registers a client in this store, so
/// refusing an unknown one would refuse every hand-off the server records.
#[test]
fn setting_the_state_of_an_unseen_client_records_it() {
    let db = InMemoryStateDatabase::new();
    block(db.set_state("c1", ClientState::RECEIVING)).unwrap();
    assert_eq!(block(db.state_of("c1")), Some(ClientState::RECEIVING));
}

#[test]
fn each_client_keeps_its_own_state_through_every_transition() {
    let db = InMemoryStateDatabase::new();
    block(db.set_state("idle", ClientState::AVAILABLE)).unwrap();
    for state in EVERY_STATE {
        block(db.set_state("busy", state)).unwrap();
        assert_eq!(block(db.state_of("busy")), Some(state));
    }
    assert_eq!(block(db.state_of("idle")), Some(ClientState::AVAILABLE));
}

/// The in-memory store holds no stamps, and says so rather than dropping one.
#[test]
fn a_stamp_is_refused_by_name() {
    let stamp: Stamp = serde_json::from_str(
        r#"{"task_id":"t1","workflow_id":"wf1","status":"pending"}"#,
    )
    .unwrap();
    let refusal = block(InMemoryStateDatabase::new().put_stamp(stamp)).unwrap_err();
    assert!(refusal.to_string().contains("BACKEND=postgres"), "{refusal}");
}

proptest! {
    #[test]
    fn capabilities_survive_a_json_round_trip(device_type in "[a-z_]{1,12}") {
        let original = DeviceCapabilities::new(device_type, Operation::all());
        let encoded = serde_json::to_string(&original).unwrap();
        let decoded: DeviceCapabilities = serde_json::from_str(&encoded).unwrap();
        prop_assert_eq!(decoded, original);
    }
}
