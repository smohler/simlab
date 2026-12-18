use crate::parameters::Parameters;
use crate::periodic::generate_periodic;
use crate::streams::{assign_deadlines, assign_tickets};
use rand::Rng;
use rand::SeedableRng;

/// The entry of an experiment file an experiment came from: its position, and what people call it
/// ("Experiment 3" when it has no name).
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub index: usize,
    pub name: std::sync::Arc<str>,
}

/// A single demand event representing an experiment request.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct DemandEvent {
    pub time: f64,
    pub experiment_id: usize,
    pub samples: usize,
    pub steps: usize,
    /// Priority label: declared in a file, or drawn by the priority stream. `None` = none
    /// assigned, and an explicit 0 is `Some(0)`, a real priority (rebuild slice 3; it was a
    /// `u8` whose 0 meant "unset"). Omitted from the staged `demand.json` when `None`, so the
    /// bridge's `#[serde(default)] priority: u8` still reads it as 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
    /// multilevel CLASS, declared in a file (`class`). multilevel reads it (rebuild slice 9); with none it bands
    /// the `priority`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<u8>,
    /// The recurring TASK this job belongs to: declared in a file (`task`), or the generated
    /// stream's own id (`stream-<i>`, rebuild slice 7a). Every job of one task has the same
    /// `period` (`protocol` refuses a file where they differ). dms and rms rank on the task.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// The event came from an experiment FILE, not from `generate`: a file's labels are
    /// declared, never supplied by a stream, which is what `Results.inputs` reports
    /// (`scheduler::inputs::report`). Not on the wire.
    #[serde(skip)]
    pub from_file: bool,
    /// The file entry it came from, when the entry has a name or a count: what its results are
    /// reported under (`Results.by_experiment`). Nothing ranks on it. Not on the wire.
    #[serde(skip)]
    pub entry: Option<Entry>,
    /// Absolute due date (minutes), a label drawn independently of complexity or declared in
    /// an experiment file. edf, dms and llf rank on it (at every instrument, from slice 7a);
    /// `Results.deadlines` counts how many were met. `None` = no deadline.
    #[serde(default)]
    pub deadline: Option<f64>,
    /// Recurrence period (minutes) of a periodic arrival: each GENERATED stream draws its own
    /// (`periodic_period` to `periodic_period_max`) and names its task; a file declares one per
    /// task. `None` = a one-shot arrival, which rms serves as background work.
    #[serde(default)]
    pub period: Option<f64>,
    /// Share label (tickets), drawn independently of complexity. lottery, stride,
    /// cfs and wfq share instrument time by it, charged in real instrument-minutes per
    /// experiment. `None` = no share assigned (default, `ticket_max == 0`); a missing
    /// count is one ticket, reported in `Results.inputs`.
    #[serde(default)]
    pub tickets: Option<usize>,
    /// The experiment's PLAN, as a DAG (`paths::dag`): the instrument CLASS each step needs,
    /// which plates meet where, what must finish first, and the minutes, measured plates,
    /// discarded plates and storage minutes. Declared by a file, or drawn at arrival by
    /// [`generate`] (rebuild slice 4, Q4), so nothing about the experiment is decided while
    /// it is walked. `paths::plan::Plan::from_dag` reads it as the engine's `Plan`.
    ///
    /// A field on the event, not a side table: `finalize` reassigns every
    /// `experiment_id`, and periodic events all enter with `experiment_id: 0`, so
    /// a map keyed by pre-`finalize` id would scramble AND collide. `Arc` because
    /// the event is cloned per dispatch and per preemption rival.
    ///
    /// `Option` only so an event can be built field by field: `generate` and `protocol::load`
    /// always attach one, and the engine panics, saying so, on an event built without one (a
    /// caller's bug, not an input: no front end can submit one).
    #[serde(skip, default)]
    pub dag: Option<std::sync::Arc<crate::paths::ExperimentDag>>,
}

/// Generate exactly `total_experiments` demand events over the window [0, T).
/// Arrivals are placed by the area-preserving sampler: curve params (burstiness,
/// cyclicality, peak_hour) reshape WHEN they land, never HOW MANY. Each event's plan is a
/// function of the parameters and the seed (`Parameters::class_mix`), never of the lab; only
/// the lab never enters (`paths::plan::draw`).
pub fn generate(params: &Parameters, seed: u64) -> Vec<DemandEvent> {
    // S-151: selecting a scheduler enables the stream it ranks on, so the streams are resolved
    // HERE, before any of them draws. Every consumer goes through this function, which is why
    // the mechanism is not a flag at one call site.
    let params = &crate::inputs::supply(&params.scheduler_type, params).0;
    let mut events = generate_aperiodic(params, seed);
    events.extend(generate_periodic(params, seed));
    crate::priorities::assign_priorities(&mut events, params, seed);
    assign_deadlines(&mut events, params, seed);
    assign_tickets(&mut events, params, seed);
    // Before `finalize`, and before the engine reads these events: every rule ranks on the
    // event's plan (`ExpView::new` reads it once, at the start of the run), so a plan drawn any
    // later would leave `event.steps` describing one shape while the run followed another.
    crate::paths::plan::draw::assign_plans(&mut events, params, seed);
    finalize(&mut events);
    events
}

fn generate_aperiodic(params: &Parameters, seed: u64) -> Vec<DemandEvent> {
    assert!(
        params.priority_max >= params.priority_min,
        "priority_max ({}) must be >= priority_min ({})",
        params.priority_max,
        params.priority_min
    );
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
    let times = crate::arrivals::sample_times(params.total_experiments, params.duration(), &curve(params), &mut rng);
    // A day batch (issue #75) still draws the curve and then sets its times aside, so the rng is
    // where it would be and every experiment is the one the spread week would hold.
    let batch = params.day_batch;
    times
        .into_iter()
        .enumerate()
        .map(|(id, t)| event_at(batch.unwrap_or(t), id, params, &mut rng))
        .collect()
}

pub(crate) fn draw_complexity(params: &Parameters, rng: &mut impl Rng) -> (usize, usize) {
    let samples = sample_complexity(params.samples_min, params.samples_max, params.samples_distribution.as_ref(), rng);
    let steps = sample_complexity(params.steps_min, params.steps_max, params.steps_distribution.as_ref(), rng);
    (samples, steps)
}

/// Curve-shape parameters for the area-preserving arrival sampler.
pub(crate) fn curve(params: &Parameters) -> crate::arrivals::CurveParams {
    crate::arrivals::CurveParams {
        burstiness: params.burstiness,
        cyclicality: params.cyclicality,
        peak_hour: params.peak_hour,
    }
}

/// Build one demand event at time `t`, drawing complexity + priority.
fn event_at(t: f64, id: usize, params: &Parameters, rng: &mut impl Rng) -> DemandEvent {
    DemandEvent {
        time: t,
        experiment_id: id,
        samples: sample_complexity(params.samples_min, params.samples_max, params.samples_distribution.as_ref(), rng),
        steps: sample_complexity(params.steps_min, params.steps_max, params.steps_distribution.as_ref(), rng),
        // S-151: `priorities::assign_priorities` fills this from its own salt. Drawing it here
        // consumed a shared-rng value only when the range was non-empty, so widening the range
        // moved every later complexity draw.
        priority: unranged_priority(params.priority_min),
        ..DemandEvent::default()
    }
}

/// Draw a per-experiment count. With no distribution the range itself is the
/// instruction — draw uniformly across it. With one, it shapes the draw and the
/// range only clamps. Never clamp a *default* constant into the range: that
/// always returns `min` and makes `max` inert.
fn sample_complexity(
    min: usize,
    max: usize,
    dist: Option<&crate::distributions::TimingDistribution>,
    rng: &mut impl Rng,
) -> usize {
    if min >= max {
        return min;
    }
    match dist {
        // Every usize draw in the simulator is made over u64. rand samples a `usize` range
        // with the platform's word, so wasm32 (32-bit usize) consumed the stream differently
        // from native and the browser's runs drifted from the CLI's: same seed, different
        // reroute counts. On a 64-bit host u64 IS usize, so native draws are unchanged.
        None => rng.r#gen_range(min as u64..=max as u64) as usize,
        Some(d) => (d.sample(rng).round() as usize).clamp(min, max),
    }
}

/// The priority every event carries when the range has width zero: `priority_min`, which was
/// "unset" when 0 (the default) and a real label otherwise.
pub(crate) fn unranged_priority(min: u8) -> Option<u8> {
    (min > 0).then_some(min)
}

pub(crate) fn sample_priority(min: u8, max: u8, rng: &mut impl Rng) -> u8 {
    if min == max {
        min
    } else {
        rng.r#gen_range(min..=max)
    }
}

/// Sort by time and reassign sequential IDs. `pub(crate)` because submitted
/// graphs (`crate::protocol`) need the same ordering and id contract the engine
/// relies on, without going through `generate`.
pub(crate) fn finalize(events: &mut [DemandEvent]) {
    events.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap());
    for (i, e) in events.iter_mut().enumerate() {
        e.experiment_id = i;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parameters::Parameters;

    fn with_n(total_experiments: usize, burstiness: f64, cyclicality: f64) -> Parameters {
        Parameters { total_experiments, burstiness, cyclicality, ..Parameters::default() }
    }

    /// The mandated invariant: exactly `total_experiments` events for every burstiness
    /// AND cyclicality — curve params reshape WHEN, never HOW MANY — time-ordered inside
    /// the window, with sequential ids, and aperiodic by default.
    #[test]
    fn area_invariant_event_count_equals_n() {
        for &b in &[0.0, 0.5, 1.0] {
            for &c in &[0.0, 0.5, 1.0] {
                let p = with_n(750, b, c);
                let ev = generate(&p, 42);
                assert_eq!(ev.len(), 750, "burstiness={b} cyclicality={c}");
                assert!(ev.windows(2).all(|w| w[0].time <= w[1].time) && ev.iter().all(|e| e.time < p.duration()));
                assert!(ev.iter().enumerate().all(|(i, e)| e.experiment_id == i && e.period.is_none()));
            }
        }
    }

    fn with_periodic(n: usize, streams: usize, period: f64) -> Parameters {
        Parameters { total_experiments: n, periodic_experiments: streams, periodic_period: period, ..Parameters::default() }
    }

    /// Periodic streams are ADDED on top of the aperiodic N (which stays conserved), and
    /// each stream re-arrives at t0, t0+P, t0+2P...
    #[test]
    fn periodic_streams_are_additive_and_recur_at_their_period() {
        let ev = generate(&with_periodic(100, 3, 240.0), 42);
        assert_eq!(ev.iter().filter(|e| e.period.is_none()).count(), 100, "aperiodic N conserved");
        assert!(ev.iter().any(|e| e.period == Some(240.0)), "periodic arrivals added");
        let mut times: Vec<f64> = generate(&with_periodic(0, 1, 300.0), 42).iter().map(|e| e.time).collect();
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!(times.len() >= 2, "stream must recur");
        assert!(times.windows(2).all(|w| (w[1] - w[0] - 300.0).abs() < 1e-6), "{times:?}");
    }
}
