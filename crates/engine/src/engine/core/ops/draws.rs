//! What a service really takes: the planned minutes, or a draw at the visit. Moved out of
//! `dispatch.rs` when that file crossed the length limit; the move was behaviour-preserving.

use super::super::entry::{Entry, NodeId, Visit};
use super::super::state::Core;
use crate::engine::experiment_seed;
use rand::rngs::StdRng;
use rand::SeedableRng;

/// "SERV". Owned by the draws of instruments whose own time is a distribution.
pub const SERVE_SEED_SALT: u64 = 0x53_45_52_56;
/// "STEP". Owned by the draws of a file's steps whose `duration` is a distribution: a stream of
/// its own, so a file of fixed durations draws from `SERVE_SEED_SALT` exactly what it did.
pub const STEP_SEED_SALT: u64 = 0x53_54_45_50;
/// 2^64 / phi: scatters the (step, plate) key before it meets the experiment's seed.
const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

impl Core<'_> {
    /// What `entry` really takes at `node`: its planned minutes, unless the time is DRAWN at the
    /// visit (`draws_at`): a step whose file states a distribution (its own draw on any instrument,
    /// from `STEP_SEED_SALT`), a step served by an instrument whose own time is a distribution, or
    /// a stage a file left unstated (the instrument's own time). Each draw comes from a stream of
    /// its own per (experiment, step, plate, visit), so it depends on neither the rule nor the
    /// order of service. The queue and the rule keep the planned figure, the draw's mean.
    pub(in super::super) fn served_minutes(&self, entry: &Entry, node: NodeId) -> f64 {
        if !self.draws_at(entry, node) {
            return entry.minutes;
        }
        let key = (u64::from(entry.step) << 20) | (u64::from(entry.plate.unwrap_or(u16::MAX)) << 3) | entry.visit as u64;
        let stream = |salt: u64| StdRng::seed_from_u64(experiment_seed(self.seed, entry.exp) ^ salt ^ key.wrapping_mul(GOLDEN));
        let (plan, graph, params) = (&self.exps.get(entry.exp).plan, self.graph, self.params);
        if let (Visit::Process, Some(m)) = (entry.visit, plan.step_draw(entry.step as usize, &mut stream(STEP_SEED_SALT))) {
            return m;
        }
        let mut rng = stream(SERVE_SEED_SALT);
        match entry.visit {
            Visit::Retrieve => crate::paths::STAGING_TIME + graph.sample_duration(node, params, &mut rng),
            Visit::Return => graph.sample_duration(node, params, &mut rng),
            _ => plan.served_on(entry.step as usize, node, graph, params, &mut rng),
        }
    }

    /// Is `entry`'s time at `node` drawn at the visit rather than planned?
    fn draws_at(&self, entry: &Entry, node: NodeId) -> bool {
        let plan = &self.exps.get(entry.exp).plan;
        let plate = || &plan.plates[entry.plate.unwrap_or(0) as usize];
        let own = self.graph.nodes[node].processing.as_ref().is_some_and(|d| !d.is_constant());
        match entry.visit {
            Visit::Process | Visit::Measure => {
                let step = &plan.steps[entry.step as usize];
                own || step.own_time || step.spread.is_some()
            }
            Visit::Retrieve => plate().own_retrieve,
            Visit::Return => plate().own_return,
            Visit::Park => false,
        }
    }
}
