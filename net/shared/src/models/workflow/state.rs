// Re-export state types from statedb module
pub use super::statedb::ClientState;

#[cfg(test)]
mod tests {
    // Re-export only: the one failure mode is this path drifting into a separate enum with
    // the same variant names, which would compile everywhere and silently break state
    // comparisons across module boundaries. take_statedb() only accepts the enum declared
    // in statedb, so feeding it a value named through this module proves they are one type.
    use super::*;

    fn take_statedb(state: super::super::statedb::ClientState) -> bool {
        state == super::super::statedb::ClientState::AVAILABLE
    }

    #[test]
    fn the_re_export_is_the_statedb_enum() {
        assert!(take_statedb(ClientState::AVAILABLE));
        assert!(!take_statedb(ClientState::PROCESSING));
    }

    #[test]
    fn both_variants_survive_a_json_round_trip() {
        for original in [ClientState::AVAILABLE, ClientState::PROCESSING] {
            let encoded = serde_json::to_string(&original).unwrap();
            let decoded: ClientState = serde_json::from_str(&encoded).unwrap();
            assert_eq!(decoded, original);
        }
    }
}
