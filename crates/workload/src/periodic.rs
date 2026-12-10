//! The recurring (periodic) demand streams: each stream is a TASK with its own id and period.
//! Moved out of `streams.rs` (rebuild slice 7a), which the per-stream task and period would
//! have pushed past the file limit; `generate_periodic` and the draws are the same code, now with
//! a task id and a period per stream. The other label streams stay in `streams.rs`.

use crate::demand::DemandEvent;
use crate::parameters::Parameters;
use rand::Rng;
use rand::SeedableRng;

/// Salt for the periodic-stream rng so its draws never perturb the aperiodic
/// complexity/priority/deadline streams — baseline stays byte-identical.
const PERIODIC_SEED_SALT: u64 = 0x50_45_52_49_00; // "PERI"

/// Salt for the per-stream period draw, so a period range moves no other stream's draws.
const PERIOD_SEED_SALT: u64 = 0x50_52_44_53_00; // "PRDS"

/// Layer `periodic_experiments` recurring streams on top of the aperiodic pool.
/// Each stream is a TASK (rebuild slice 7a): it carries its own task id (`stream-<i>`) and its
/// own period T, drawn once per stream from `[periodic_period, periodic_period_max)` (every
/// stream at `periodic_period` when the range is off), starts at an independent offset in
/// [0,T) and re-arrives every T minutes over [0,window). The periods come from their OWN salted
/// rng, so a range switched on moves no other draw. Empty when count is 0.
pub(crate) fn generate_periodic(params: &Parameters, seed: u64) -> Vec<DemandEvent> {
    if params.periodic_experiments == 0 || params.periodic_period <= 0.0 {
        return Vec::new();
    }
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed ^ PERIODIC_SEED_SALT);
    let mut periods = rand::rngs::StdRng::seed_from_u64(seed ^ PERIOD_SEED_SALT);
    (0..params.periodic_experiments)
        .flat_map(|i| periodic_stream(params, (i, stream_period(params, &mut periods)), &mut rng))
        .collect()
}

/// One stream's period: uniform over the configured range, or `periodic_period` when the
/// range is off (`periodic_period_max` not above it).
fn stream_period(params: &Parameters, rng: &mut impl Rng) -> f64 {
    let (lo, hi) = (params.periodic_period, params.periodic_period_max);
    if hi > lo { rng.r#gen_range(lo..hi) } else { lo }
}

/// One periodic stream, `(index, period)`: draw complexity once, then emit an event at every
/// period multiple from a random phase offset until the window ends. Every event names the
/// task.
fn periodic_stream(params: &Parameters, (index, period): (usize, f64), rng: &mut impl Rng) -> Vec<DemandEvent> {
    let offset = rng.r#gen_range(0.0..period);
    let (samples, steps) = crate::demand::draw_complexity(params, rng);
    let mut events = Vec::new();
    let mut t = offset;
    while t < params.duration() {
        let mut e = periodic_event(t, samples, steps, period, params, rng);
        e.task = Some(format!("stream-{index}"));
        events.push(e);
        t += period;
    }
    events
}

fn periodic_event(t: f64, samples: usize, steps: usize, period: f64, params: &Parameters, rng: &mut impl Rng) -> DemandEvent {
    DemandEvent {
        time: t,
        experiment_id: 0,
        samples,
        steps,
        priority: periodic_priority(params, rng),
        period: Some(period),
        ..DemandEvent::default()
    }
}

/// Drawn from the periodic rng whatever the range (the draw count must not depend on it), and
/// a label only where the range is wide or its floor is non-zero (`demand::unranged_priority`).
fn periodic_priority(params: &Parameters, rng: &mut impl Rng) -> Option<u8> {
    let (lo, hi) = (params.priority_min, params.priority_max);
    let p = crate::demand::sample_priority(lo, hi, rng);
    if hi > lo { Some(p) } else { crate::demand::unranged_priority(p) }
}
