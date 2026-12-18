//! A step's place in time, in the event core (`paths::window`): its declared release
//! ([`release`], issue #24) and its expiry ([`expiry`], issue #23). The state it keeps is
//! [`Windows`], one field of the run.

pub mod expiry;
mod release;

use super::entry::{ExpId, Map};
use expiry::Watch;

/// The run's window state: the plates on their way back to storage to wait for a release, by
/// (experiment, plate), and how many each experiment still has on the way; the released jobs
/// that may still expire, those that expired while travelling, and how many plate-visits expired.
#[derive(Clone, Debug, Default)]
pub(super) struct Windows {
    stowing: Map<(ExpId, u16), ()>,
    outstanding: Map<ExpId, usize>,
    watched: Map<Watch, ()>,
    in_transit: Map<Watch, ()>,
    pub expired: usize,
    /// Each named step's visits, by job (`engine::bystep`, issue #31).
    pub steps: crate::engine::bystep::StepBook<Watch>,
}

impl Windows {
    /// What the run reports: plate-visits expired, and each named step's row.
    pub fn report(self) -> (usize, Vec<crate::engine::StepResult>) {
        (self.expired, self.steps.rows())
    }
}
