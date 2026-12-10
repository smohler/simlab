//! `[DemandEvent]` → a submission [`crate::workflow`] can translate.
//!
//! T-232 translates the SUBMITTED types, which is the `--experiments` path. On the
//! default path — the one B-29's `Done when:` names — the host stages `demand.json` as a
//! bare `[DemandEvent]` array whose `samples` and `steps` are **counts**
//! (`crates/workload/src/demand.rs:11-12`), not a stage list. `input::requested` tolerates both forms
//! because all it does is count, and that tolerance is what hid the gap.
//!
//! The synthesized shape is a chain: `retrieve -> rounds -> measurement -> return` over all
//! samples. **It is not the host's plan, at any config, and no run executes it** (checked at
//! rebuild slice 5b, DEFERRED [5b]): since S-41c the host's engine walks every experiment's own
//! plan (`paths::plan`, drawn at arrival since rebuild slice 4) in the HOST process over the
//! `Cloud` transport, and submits each visit to the fleet as an operation. The staged
//! `demand.json` reaches the bridge only to be COUNTED (`input::requested`, before a bring-up),
//! and a detached host reads its params and draws its own week. So `submission` below serves a
//! hand-authored or hand-staged file translated by a person or a test, never a run's
//! experiments; `DemandEvent.dag` being `#[serde(skip)]` loses nothing a run reads. The cloud
//! equivalence suite (`tests/it/cloud/equivalence`) is what pins "a cloud run walks the host's
//! plan": local and cloud settle the same week identically.

use crate::workflow::{Protocol, Step, Submission};

/// The kinds a synthesized processing round cycles through, in order.
///
/// The host draws each step's class from its own plan stream, weighted by instrument counts
/// (`paths::plan::draw`), and the bridge cannot reproduce those draws — different rng, different
/// call order. Cycling is the deterministic stand-in that keeps the CLASS spread right:
/// pinning every round to one kind would pile the whole run onto one instrument class and
/// misreport facility utilization, which is half of what a distributed run is for.
///
/// Three, not four: the fourth default processing type is Single/Short, which is
/// trait-identical to `STORAGE_TRAITS`, and `protocol.rs`'s vocabulary has no processing
/// name for it — the only name mapping to those traits is `storage`, and emitting that
/// would route a processing round onto a storage device.
const PROCESSING_KINDS: [&str; 3] = ["liquid", "liquidslow", "incubate"];

/// One staged demand event. Only the five fields a protocol needs; the scheduler-input
/// streams (`tickets`, `period`) are the HOST scheduler's
/// business and net has its own. Unknown fields are tolerated, like every other mirror
/// at this boundary.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Event {
    pub samples: usize,
    pub steps: usize,
    #[serde(default)]
    pub time: f64,
    #[serde(default)]
    pub priority: u8,
    #[serde(default)]
    pub deadline: Option<f64>,
}

/// Either staged form: an ARRAY is demand (counts, synthesized here), an OBJECT is a
/// hand-authored submission (stages already declared, passed through untouched).
pub fn submission(text: &str) -> Result<Submission, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("experiments file: {e}"))?;
    if value.is_array() {
        let events: Vec<Event> =
            serde_json::from_value(value).map_err(|e| format!("demand events: {e}"))?;
        return Ok(Submission { experiments: events.iter().enumerate().map(protocol).collect() });
    }
    serde_json::from_value(value).map_err(|e| format!("submission: {e}"))
}

/// `steps` sequential rounds over every sample. `duration` is left at zero — "however
/// long that instrument takes" — instrument time is the host's to draw and to send
/// (S-38); re-deriving it here would put a second source of truth for it on the far
/// side of the boundary.
fn protocol((index, event): (usize, &Event)) -> Protocol {
    let samples: Vec<u16> = (0..event.samples.max(1) as u16).collect();
    let steps = (0..event.steps.max(1))
        .map(|round| Step {
            kind: PROCESSING_KINDS[(index + round) % PROCESSING_KINDS.len()].to_string(),
            samples: samples.clone(),
            deps: if round == 0 { Vec::new() } else { vec![round - 1] },
            duration: 0.0,
        })
        .collect();
    Protocol {
        samples: event.samples.max(1),
        steps,
        submit_time: event.time,
        priority: event.priority,
        deadline: event.deadline,
    }
}

#[cfg(test)]
#[path = "demandtests.rs"]
mod demandtests;
