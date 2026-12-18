//! The lab's carriers on the graph (`[[carrier]]`, `lab_manifest::carry`): for each kind, how many
//! units, which built benches it serves (a copy of a zone's bench is served by whoever serves the
//! bench it copies), and its hours.

use super::copies::Built;
use crate::parameters::Hours;
use lab_manifest::{Carrier, CarrierKind};

/// One kind of carrier as the run sees it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CarrierPool {
    pub name: String,
    pub kind: CarrierKind,
    pub count: usize,
    /// Built bench indices (`Node::bench`) it serves; `None`: every bench.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub benches: Option<Vec<usize>>,
    /// When its units work; `None`: always.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours: Option<Hours>,
}

impl CarrierPool {
    pub(super) fn of(c: &Carrier, built: &[Built]) -> Self {
        let benches = c.benches.as_ref().map(|_| built.iter().enumerate().filter(|(_, b)| c.serves(&b.bench.name)).map(|(i, _)| i).collect());
        let hours = c.hours.as_deref().map(super::ops::hours_of);
        Self { name: c.name.clone(), kind: c.kind, count: c.count, benches, hours }
    }

    /// Does it serve built bench `bench`?
    pub fn serves(&self, bench: usize) -> bool {
        self.benches.as_ref().is_none_or(|b| b.contains(&bench))
    }
}
