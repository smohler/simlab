//! The file format's two record types, moved out of `protocol/mod.rs` (behaviour-preserving)
//! when rebuild slice 4 added the plate fields a generated week's plan needs to be written
//! back exactly (`trash`, `retrieve_min`, `return_min`, `measure_min`), which took that file
//! past 250 lines.

/// One experiment graph. `steps` are the PROCESSING stages only — retrieve,
/// measurement and the return to storage are added by `dag::wrap`, so a protocol
/// never restates the parts of the facility it cannot choose.
///
/// The labels after `submit_time` are what the rules rank on, each optional, each checked in
/// `validate.rs`. A rule that ranks on one refuses a file that lacks it
/// (`scheduler::inputs::check`). What the engine does with each today: `priority`, `deadline`,
/// `tickets` and `period` reach the rules that rank on them; `class` and `task` are kept on
/// the experiment and written back when the week is saved; multilevel reads `class` and
/// rms and dms read `task`.
///
/// The plate fields after them say what happens to each plate besides its steps, every one
/// optional: `measure` names the plates measured (absent: EVERY plate, since rebuild slice 4;
/// the walk used to draw a random half; `[]` measures none, and the experiment then has no
/// measurement stage at all, which is how a file says its steps are the whole of it), `trash` the plates discarded after their last step
/// (never measured or returned; the facility needs a trash instrument), `retrieve_min` and
/// `return_min` each plate's minutes at storage, and `measure_min` the measurement's minutes.
/// An absent time is the instrument's own, drawn at the visit.
///
/// **What 0 means differs by field, and it is stated rather than unified** (rebuild slice 5b):
/// in a step's `duration` and in `measure_min`, 0 means "the instrument's own time", exactly as
/// leaving it out does; in `retrieve_min` and `return_min`, which hold one figure PER PLATE, 0 is
/// a literal 0 minutes at the storage robot (a retrieval still costs its `STAGING_TIME`). A saved
/// week writes the storage figures it ran, so a 0 there is one the week really had.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Protocol {
    /// What people call it: its results are reported under it, and nothing ranks on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// This entry stands for that many experiments, whose arrivals are drawn over the run's
    /// duration (`Parameters::duration`: a week unless `sim_duration` says otherwise; `counts.rs`).
    /// Absent = one, at `submit_time`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    /// Due this many minutes after it arrives; what a counted entry gives in place of `deadline`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_in: Option<f64>,
    pub samples: usize,
    pub steps: Vec<Step>,
    #[serde(default)]
    pub submit_time: f64,
    /// Absent = no priority; an explicit 0 is priority 0 (rebuild slice 3: it was a `u8`
    /// defaulting to 0, so "0" and "none" could not be told apart).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
    #[serde(default)]
    pub deadline: Option<f64>,
    /// A share of the lab, at least 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tickets: Option<u32>,
    /// A multilevel class.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<u8>,
    /// The recurring task this job belongs to; every job of one task declares one `period`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// The task's period T in minutes, positive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<f64>,
    /// The plates measured, each in `0..samples`, no repeats. Absent = every plate; `[]` = none,
    /// and no measurement stage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<Vec<u16>>,
    /// The plates discarded after their last step, each in `0..samples`, no repeats, none
    /// also in `measure`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trash: Option<Vec<u16>>,
    /// Minutes each plate's retrieval holds its storage instrument (staging excluded): one
    /// per plate, each 0 or more; 0 is a literal 0 (see the type's doc).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retrieve_min: Option<Vec<f64>>,
    /// Minutes each plate's return holds the storage instrument: one per plate, each 0 or more;
    /// 0 is a literal 0 (see the type's doc).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_min: Option<Vec<f64>>,
    /// Minutes of the measurement, 0 or more; 0 or absent = the station's own time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure_min: Option<f64>,
    /// The instrument type the measurement requires, as a step's `type`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure_type: Option<String>,
    /// The measurement's class, named as a step's `kind` (`Single/Short` for a single-plate reader,
    /// `Multi/Long` for a stacker reader); absent: Single/Long, as it always was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure_kind: Option<String>,
    /// The steps again, `times` times in all, each copy's releases `every` minutes after the
    /// last's (`repeat.rs`): a plate read once a day for 10 days is ONE experiment (issue #24).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<super::repeat::Repeat>,
    /// The zone its plates are kept and served in, a lab bench's `zone` (issue #30): only that
    /// zone's instruments and those of benches in no zone. Absent: any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
}

/// One declared stage: a node KIND (placement stays the scheduler's job), the
/// samples that meet there, and the stages that must finish first. `duration`
/// omitted (or 0.0) means "however long that instrument takes" — the instrument's own time,
/// drawn at the visit when it declares a distribution; a positive value is honored literally.
/// It may also be a distribution in the forms an instrument's `processing_time` takes
/// (`lab_manifest::Timing`: `{"distribution": "uniform", "min": 10, "max": 20}`, normal,
/// lognormal, exponential, gamma, beta): the plan declares its mean, honoured on any instrument,
/// and each visit is served by a draw from it (`Plan::step_draw`), whatever the serving
/// instrument's own time; the instrument's distribution neither replaces nor scales it.
///
/// `max_wait` (minutes, at least 0) marks the step TIME-SENSITIVE: it must start within that
/// long of its predecessor's finish. Since rebuild slice 5b every rule holds such a step in place
/// when it can start at once on the instrument its plate is already on (Q3), and the run counts
/// each start later than `max_wait` in `Results.time_sensitive`. Written back on save.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// What people call the step. A label: nothing reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The instrument type it requires within its class, in the lab's own words ("Incubator"). On an
    /// instrument the lab gives no type it is served all the same (`Node::serves`).
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub instrument_type: Option<String>,
    pub kind: String,
    pub samples: Vec<u16>,
    pub deps: Vec<usize>,
    #[serde(default = "own_time")]
    pub duration: lab_manifest::Timing,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_wait: Option<f64>,
    /// Minutes after the experiment's submission before which the step is not released; its
    /// plates wait in storage (issue #24, `paths::window`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_at: Option<f64>,
    /// Minutes after its release (its `release_at`, else when it became ready) by which it must
    /// START; later, it is skipped and counted expired (issue #23).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<f64>,
    /// Minutes after its release by which it should FINISH; a later finish counts late (#31).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<f64>,
    /// An experiment of its own that this step's completion releases (issue #27): a sample
    /// drawn from the plate goes on to an analyzer while the plate goes home (`spawn.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spawns: Option<Box<Protocol>>,
}


/// An absent `duration`: 0, the instrument's own time.
fn own_time() -> lab_manifest::Timing {
    lab_manifest::Timing::Fixed(0.0)
}
