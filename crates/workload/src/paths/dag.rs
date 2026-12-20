//! The experiment as a DECLARED DAG: what it needs, fixed before it is walked.
//!
//! Every experiment carries one (rebuild slice 4, Q4). A submitted file declares it
//! (`protocol`, through [`wrap`]); a generated experiment has it DRAWN at arrival
//! (`paths::plan::draw`), steps, classes, minutes, measured plates, trash points and storage
//! minutes alike, so the walk itself draws only failures, plus, on a declared lab, each
//! instrument's own time at the visit (`Graph::served_on`). There is no longer a drawn
//! walk that picked each plate's class as the plate reached a round.
//!
//! Convergence is `samples.len() > 1`. Divergence is two steps sharing a `deps`
//! entry and partitioning its samples — COMPUTED from `deps`, never stored, so
//! the two can never disagree. Termination is `terminal` plus absence from any
//! later step's `deps`.

use crate::graph::{MEASUREMENT_TRAITS, NodeTraits, STORAGE_TRAITS};
use crate::parameters::Parameters;

pub type StepId = usize;
pub type SampleId = u16;

/// One declared stage: a node KIND (not a node — placement is the scheduler's
/// job), the samples that meet there, and the steps that must finish first.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DagStep {
    pub kind: NodeTraits,
    pub samples: Vec<SampleId>,
    pub deps: Vec<StepId>,
    /// Minutes: DECLARED by a file (0 = "that instrument's own", drawn at the visit), or
    /// DRAWN from the class bin at arrival when the whole DAG is [`ExperimentDag::drawn`].
    pub duration: f64,
    /// A file's step that states its minutes as a distribution: `duration` is its mean, and each
    /// visit draws from it (`Plan::step_draw`). `None` for every other step.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spread: Option<lab_manifest::Distribution>,
    pub terminal: bool,
    /// Time-sensitive: start within this many minutes of the predecessor's finish. Only a
    /// file declares it (`protocol::Step::max_wait`); the walk does not enforce it yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_wait: Option<f64>,
    /// The instrument type it requires within its class (`Node::serves`); only a file names one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instrument_type: Option<String>,
    /// Its name, release, expiry and due time (`paths::window`); only a file declares one.
    #[serde(skip_serializing_if = "super::Window::is_empty")]
    pub window: super::Window,
}

/// A whole experiment, declared. `steps` is topologically ordered: every `deps`
/// entry is a strictly lower index, which is what lets `depth` be one pass. Index 0 is the
/// retrieve stage and the last two are measurement and the return; the measurement stage's
/// `duration` is the measurement's minutes.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct ExperimentDag {
    pub samples: u16,
    pub steps: Vec<DagStep>,
    /// The plates measured. `None` = every plate (a file that names none; the user's default
    /// since rebuild slice 4, when the walk stopped drawing a random half). A trashed plate is
    /// never measured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measure: Option<Vec<SampleId>>,
    /// Plates discarded after their last processing step: never measured, never returned.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub trash: Vec<SampleId>,
    /// Minutes each plate's retrieval holds its storage instrument, staging excluded, one per
    /// plate. `None` = the instrument's own time, drawn at the visit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retrieve: Option<Vec<f64>>,
    /// Minutes each plate's return holds the storage instrument it goes back to. `None` as above.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub returns: Option<Vec<f64>>,
    /// Every minute figure here was DRAWN from a class bin at arrival (a generated experiment),
    /// so on a declared lab it scales the instrument's own draw at the visit
    /// (`Graph::served_on`). False for a file, whose figures are literal on any instrument.
    #[serde(skip)]
    pub drawn: bool,
    /// This experiment is DERIVED work (issue #27): it arrives when step `step` of experiment
    /// `parent` is performed, not at its own submission time, due `due_in` minutes after.
    #[serde(skip)]
    pub spawned: Option<Spawned>,
    /// The zone it is kept in (issue #30): only that zone's instruments and those in no zone
    /// serve it, its storage included. `None`: any instrument.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
}

/// Where derived work comes from: the experiment (by id) and its plan step whose completion
/// releases it, and how long after its arrival it is due.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spawned {
    pub parent: usize,
    pub step: u16,
    pub due_in: Option<f64>,
}

impl ExperimentDag {
    /// Stages on the longest chain. Concurrent rounds do NOT add depth, so this
    /// is a real structural measurement rather than a restatement of `steps`.
    pub fn depth(&self) -> usize {
        let mut levels = vec![0usize; self.steps.len()];
        for (i, step) in self.steps.iter().enumerate() {
            levels[i] = 1 + step.deps.iter().map(|&p| levels[p]).max().unwrap_or(0);
        }
        levels.iter().copied().max().unwrap_or(0)
    }

    /// A step's planned minutes; a file's 0 is "the instrument's own" and plans none.
    pub fn step_minutes(step: &DagStep) -> Option<f64> {
        (step.duration > 0.0).then_some(step.duration)
    }

    /// Its measurement's class: Single/Long, unless the lab's measuring types drew another
    /// (`plan::measured`).
    pub fn measurement_class(&self) -> NodeTraits {
        self.steps.len().checked_sub(2).map_or(MEASUREMENT_TRAITS, |m| self.steps[m].kind)
    }

    /// The instrument type its measurement requires, if a file names one or the lab's measuring
    /// types drew one.
    pub fn measurement_type(&self) -> Option<&str> {
        let m = self.steps.len().checked_sub(2)?;
        self.steps[m].instrument_type.as_deref()
    }

    /// The measurement stage's planned minutes (the second-last stage).
    pub fn measurement_minutes(&self) -> Option<f64> {
        self.steps.len().checked_sub(2).and_then(|i| Self::step_minutes(&self.steps[i]))
    }

    /// The plates measured, in plate order: the declared or drawn list, else every plate, never
    /// a trashed one.
    pub fn measured(&self) -> Vec<SampleId> {
        let all: Vec<SampleId> = (0..self.samples).collect();
        let listed = self.measure.as_deref().unwrap_or(&all);
        all.iter().copied().filter(|p| listed.contains(p) && !self.trash.contains(p)).collect()
    }

    /// The stages a walk visits: every step, but the measurement stage when no plate is measured
    /// (`"measure": []`, or every plate trashed), which `Plan::from_dag` leaves out of the plan.
    pub fn visited(&self) -> impl Iterator<Item = &DagStep> {
        let skip = self.measured().is_empty().then(|| self.steps.len().checked_sub(2)).flatten();
        self.steps.iter().enumerate().filter(move |(i, _)| Some(*i) != skip).map(|(_, s)| s)
    }
}

/// The same layout `plan::draw` emits, built from SUBMITTED processing stages instead
/// of drawn ones: retrieve at index 0, the caller's stages shifted by one, then
/// measurement + the terminal return. Sharing `stage`/`close_out` with the generator is
/// the point — a submitted graph and a generated one are the same object, so
/// `processing_steps`' index slicing and `depth`'s one pass hold for both.
///
/// `deps` in `user` are 0-based over the caller's own stages; they are reindexed
/// by +1 here, and a stage with no deps is attached to the retrieve stage. The
/// caller (`crate::protocol`) has already checked they point strictly backwards.
pub(crate) fn wrap(samples: usize, user: Vec<DagStep>, params: &Parameters) -> ExperimentDag {
    let all: Vec<SampleId> = (0..samples.max(1) as SampleId).collect();
    let mut steps = vec![stage(STORAGE_TRAITS, all.clone(), Vec::new(), params, false)];
    for mut s in user {
        s.deps = if s.deps.is_empty() { vec![0] } else { s.deps.iter().map(|&d| d + 1).collect() };
        steps.push(s);
    }
    let frontier = leaves(&steps);
    close_out(steps, all, frontier, params, samples)
}

/// Steps nothing else depends on. Measurement waits for these rather than for
/// every stage: the two are equivalent in time (a dependency always finishes
/// before its dependent) but only this one keeps `deps` readable.
fn leaves(steps: &[DagStep]) -> Vec<StepId> {
    (0..steps.len())
        .filter(|i| !steps.iter().any(|s| s.deps.contains(i)))
        .collect()
}

/// Measurement then return-to-storage, the only `terminal` step.
pub(super) fn close_out(
    mut steps: Vec<DagStep>,
    all: Vec<SampleId>,
    frontier: Vec<StepId>,
    params: &Parameters,
    samples: usize,
) -> ExperimentDag {
    let measure = steps.len();
    // 0 minutes: the measurement station's own time unless a file states one (`measure_min`)
    // or the generator draws one.
    let measuring = DagStep { duration: 0.0, ..stage(MEASUREMENT_TRAITS, all.clone(), frontier, params, false) };
    steps.push(measuring);
    steps.push(stage(STORAGE_TRAITS, all, vec![measure], params, true));
    ExperimentDag { samples: samples.max(1) as u16, steps, ..ExperimentDag::default() }
}

/// `duration` is the ANALYTIC mean for the kind, never a fresh draw: a declared
/// duration that resampled would make the declaration disagree with the walk. The generator
/// overwrites it with a drawn figure (`plan::draw`).
pub(super) fn stage(
    kind: NodeTraits,
    samples: Vec<SampleId>,
    deps: Vec<StepId>,
    params: &Parameters,
    terminal: bool,
) -> DagStep {
    DagStep { duration: kind.processing_time(params), spread: None, kind, samples, deps, terminal, max_wait: None, instrument_type: None, window: super::Window::default() }
}

