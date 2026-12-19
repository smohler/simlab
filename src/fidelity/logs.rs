//! Reading back what a run's containers said (S-107a).
//!
//! The guest reads every fleet pod's output live while the cluster is up, and `--down`
//! archives it under `target/fleet/archive/<workflow>/logs.json`, keyed by
//! [`super::workflow`], before the cluster (and every pod's stdout) is deleted.
//!
//! This is a READ, not a lifecycle verb. It brings nothing up and touches no device, so it
//! is the one bridge call that is useful with the whole fleet gone. Which is the point: the
//! interesting logs are a finished run's.
//!
//! No drop guard, for the same reason [`super::deploy`] has none: this did not bring a
//! fleet up, so it must not take one down. Teardown is `--down`'s job, and a read that
//! stopped a fleet mid-run would be a read with a side effect.

use crate::protocol::FacilitySpec;

use super::bridge;

/// `netbridge <dir> --logs`. Named here rather than inlined so the guest's flag and the
/// host's call site are one grep apart.
pub const VERB: &str = "--logs";

/// One archived line, as the guest's `json_agg` emits it. `stamped` is docker's own
/// `--timestamps` prefix (RFC3339, real time) kept as the string it was: it is the
/// container's clock, not sim time, and parsing it here would invite comparing the two.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LogLine {
    pub service: String,
    pub stamped: String,
    pub line: String,
}

/// Every line this spec's run archived, oldest first.
///
/// Staged with NO demand (`&[]`): `--logs` reads `facility.json` for the workflow id and
/// nothing else, and writing a demand array a read never opens would only make the caller
/// generate arrivals to look at logs.
pub fn fetch(spec: &FacilitySpec) -> Result<Vec<LogLine>, String> {
    let exe = bridge::resolve("the fleet's logs (the Logs sheet)")?;
    let dir = bridge::stage(&[], spec)?;
    parse(&bridge::invoke(&exe, &dir, VERB)?)
}

/// An empty answer is empty, not a parse error: a run that logged nothing, and a virgin
/// volume, both come back as `[]` — and a bridge that printed nothing at all is the same
/// fact, not a failure to report.
fn parse(text: &str) -> Result<Vec<LogLine>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(text).map_err(|e| format!("unreadable log rows: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_output_is_no_lines_not_an_error() {
        assert_eq!(parse("").unwrap(), Vec::new());
        assert_eq!(parse("  \n").unwrap(), Vec::new());
        assert_eq!(parse("[]").unwrap(), Vec::new());
    }

    #[test]
    fn reads_the_rows_the_guest_aggregates() {
        let json = r#"[{"service":"device-1","stamped":"2026-01-01T00:00:00Z","line":"ready"}]"#;
        let rows = parse(json).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].service, "device-1");
        assert_eq!(rows[0].line, "ready");
    }

    #[test]
    fn a_psql_error_is_reported_not_swallowed_as_zero_lines() {
        let err = parse("ERROR:  relation \"logs\" does not exist").unwrap_err();
        assert!(err.contains("unreadable log rows"), "{err}");
    }
}
