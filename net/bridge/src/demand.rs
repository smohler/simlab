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

/// The kinds a synthesized processing round may take, one per processing class, each with
/// the index of its weight in the host's `class_mix` (Single/Long, Multi/Short, Multi/Long,
/// Single/Short). Storage and trash are not processing and have no weight.
///
/// The host draws each step's class from its own plan stream, weighted by `class_mix`
/// (`paths::plan::draw`), and the bridge cannot reproduce those draws — different rng,
/// different call order. [`Rounds`] is the deterministic stand-in that keeps the CLASS
/// spread right by the same four weights (#135; it used to cycle through the first three
/// classes and ignore the weights). Pinning every round to one kind would pile the whole
/// run onto one instrument class and misreport facility utilization.
///
/// Table order breaks ties, so equal weights on the first three give Multi/Short, Multi/Long,
/// Single/Long, the order the cycle had.
const PROCESSING_KINDS: [(&str, usize); 4] =
    [("Multi/Short", 1), ("Multi/Long", 2), ("Single/Long", 0), ("Single/Short", 3)];

/// Smooth weighted round-robin over [`PROCESSING_KINDS`]: each round adds every kind's
/// weight to its credit and takes the kind with the most, which pays the total back. Over
/// any stretch of rounds the counts track the weights as closely as whole rounds can, a
/// kind of weight 0 is never taken, and the sequence is a function of the mix alone.
struct Rounds {
    weights: [f64; 4],
    credit: [f64; 4],
    total: f64,
}

impl Rounds {
    /// The host's own `check_class_mix`, restated: finite, not negative, not all zero.
    fn new(mix: &[f64; 4]) -> Result<Self, String> {
        if mix.iter().any(|w| !w.is_finite() || *w < 0.0) {
            return Err(format!("class_mix {mix:?}: every weight must be finite and not negative"));
        }
        let weights = PROCESSING_KINDS.map(|(_, i)| mix[i]);
        let total: f64 = weights.iter().sum();
        if total <= 0.0 {
            return Err("class_mix is all zero: no class would be drawn for a round".to_string());
        }
        Ok(Self { weights, credit: [0.0; 4], total })
    }

    fn draw(&mut self) -> &'static str {
        let mut best = 0;
        for (i, w) in self.weights.iter().enumerate() {
            self.credit[i] += w;
            if self.credit[i] > self.credit[best] {
                best = i;
            }
        }
        self.credit[best] -= self.total;
        PROCESSING_KINDS[best].0
    }
}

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

/// Either staged form: an ARRAY is demand (counts, synthesized here, each round's class
/// drawn by `mix`, the staged facility's `class_mix`), an OBJECT is a hand-authored
/// submission (stages already declared, passed through untouched).
pub fn submission(text: &str, mix: &[f64; 4]) -> Result<Submission, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("experiments file: {e}"))?;
    if value.is_array() {
        let events: Vec<Event> =
            serde_json::from_value(value).map_err(|e| format!("demand events: {e}"))?;
        let mut rounds = Rounds::new(mix)?;
        return Ok(Submission { experiments: events.iter().map(|e| protocol(e, &mut rounds)).collect() });
    }
    serde_json::from_value(value).map_err(|e| format!("submission: {e}"))
}

/// `steps` sequential rounds over every sample, their classes the next ones `rounds`
/// gives, so the spread runs on across experiments. `duration` is left at zero —
/// "however long that instrument takes" — instrument time is the host's to draw and to
/// send (S-38); re-deriving it here would put a second source of truth for it on the far
/// side of the boundary.
fn protocol(event: &Event, rounds: &mut Rounds) -> Protocol {
    let samples: Vec<u16> = (0..event.samples.max(1) as u16).collect();
    let steps = (0..event.steps.max(1))
        .map(|round| Step {
            kind: rounds.draw().to_string(),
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
