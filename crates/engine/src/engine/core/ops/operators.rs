//! OPERATORS (issue #28): a run at an instrument that states `load` minutes needs an operator to
//! start it, busy for those minutes, and one that states `unload` needs an operator when it
//! ends, busy for those minutes, while the instrument holds its plates until they are off. The
//! lab's `[operators]` say how many there are and their hours (absent: the lab's); a load starts
//! only inside them, and an unload waits for them, so a run that ends at night is unloaded at the
//! next opening (an analyzer's run that ends overnight is taken off in the morning). Unloads are served before
//! loads, since each frees an instrument. Without `[operators]` there are as many as needed,
//! whenever needed, and only the minutes count. Carries between instruments stay transit, with no
//! operator: an attended hand-off onto a deck is the instrument's `load`.

use super::super::entry::{Map, NodeId};
use super::super::events::Kind;
use super::super::state::Core;
use crate::engine::OperatorUse;
use crate::graph::Crew;
use crate::parameters::Hours;

/// The crew's state: who is free, the instruments waiting to load or to be unloaded, the runs
/// ended and not yet unloaded (with when they started and the device's own wait), and the tally.
#[derive(Clone, Debug, Default)]
pub(in super::super) struct Shift {
    crew: Option<Crew>,
    free: usize,
    to_load: Vec<NodeId>,
    /// Instruments waiting for an operator to load, counted once per wait.
    blocked: Map<NodeId, ()>,
    to_unload: Vec<NodeId>,
    ended: Map<NodeId, (f64, f64)>,
    pub tally: OperatorUse,
    woken: f64,
}

impl Shift {
    pub fn of(crew: Option<Crew>) -> Self {
        let free = crew.map_or(0, |c| c.count);
        Self { crew, free, tally: OperatorUse { count: free, ..OperatorUse::default() }, woken: f64::NEG_INFINITY, ..Self::default() }
    }
}

impl Core<'_> {
    fn crew_hours(&self) -> Option<Hours> {
        self.shift.crew.map(|c| c.hours.unwrap_or(self.layout.hours))
    }

    /// May `node` start a run now, as far as its load goes? If not, it waits for an operator.
    pub(in super::super) fn may_load(&mut self, node: NodeId) -> bool {
        if self.graph.nodes[node].ops.load == 0.0 || self.operator_ready() {
            return true;
        }
        if !self.shift.to_load.contains(&node) {
            self.shift.to_load.push(node);
        }
        self.shift.tally.waits += usize::from(self.shift.blocked.insert(node, ()).is_none());
        self.wake_crew_at_opening();
        false
    }

    /// An operator is free now and on shift (always, without `[operators]`).
    pub(in super::super) fn operator_ready(&self) -> bool {
        self.crew_hours().is_none_or(|h| h.is_open(self.now) && self.shift.free > 0)
    }

    /// A run starts at `node` now: its load takes an operator. Its minutes.
    pub(in super::super) fn load(&mut self, node: NodeId) -> f64 {
        let minutes = self.graph.nodes[node].ops.load;
        if minutes > 0.0 {
            self.shift.blocked.remove(&node);
            self.take_operator(minutes);
        }
        minutes
    }

    /// The run started at `start` ended at `node` now: true if it waits to be unloaded first.
    pub(in super::super) fn awaits_unload(&mut self, node: NodeId, start: f64, idle: f64) -> bool {
        if self.graph.nodes[node].ops.unload == 0.0 {
            return false;
        }
        self.shift.ended.insert(node, (start, idle));
        self.shift.to_unload.push(node);
        self.shift.tally.waits += usize::from(!self.operator_ready());
        self.crew_wake();
        true
    }

    /// A [`Kind::Crew`]: an operator came free or the shift opened. Unloads first, then loads.
    pub(in super::super) fn crew_wake(&mut self) {
        while !self.shift.to_unload.is_empty() && self.operator_ready() {
            let node = self.shift.to_unload.remove(0);
            let minutes = self.graph.nodes[node].ops.unload;
            self.take_operator(minutes);
            self.events.push(self.now + minutes, Kind::Unloaded(node));
        }
        if !self.shift.to_unload.is_empty() {
            self.wake_crew_at_opening();
        }
        std::mem::take(&mut self.shift.to_load).into_iter().for_each(|n| self.servers.touch(n));
    }

    /// A [`Kind::Unloaded`]: `node`'s run is off the deck; it ends now.
    pub(in super::super) fn unloaded(&mut self, node: NodeId) {
        let (start, idle) = self.shift.ended.remove(&node).expect("an unload of a run that ended");
        self.finish_run(node, (start, idle, self.now));
    }

    /// An operator is busy for `minutes` from now (none is taken without `[operators]`).
    fn take_operator(&mut self, minutes: f64) {
        self.shift.tally.busy_minutes += minutes;
        if self.shift.crew.is_some() {
            self.shift.free -= 1;
            self.events.push(self.now + minutes, Kind::Crew(true));
        }
    }

    /// An operator's work ended: one more is free.
    pub(in super::super) fn operator_free(&mut self) {
        self.shift.free += 1;
        self.crew_wake();
    }

    /// The crew is off shift: wake it at its next opening, once.
    fn wake_crew_at_opening(&mut self) {
        let Some(hours) = self.crew_hours() else { return };
        let at = hours.next_open(self.now);
        if at > self.now && at != self.shift.woken {
            self.shift.woken = at;
            self.events.push(at, Kind::Crew(false));
        }
    }

    /// The crew's figures for the run, over `span` minutes.
    pub(in super::super) fn crew_report(&self, span: f64) -> Option<OperatorUse> {
        let hours = self.crew_hours()?;
        let staffed = self.shift.tally.count as f64 * span * hours.span() / 1440.0;
        let busy_pct = if staffed > 0.0 { 100.0 * self.shift.tally.busy_minutes / staffed } else { 0.0 };
        Some(OperatorUse { busy_pct, ..self.shift.tally })
    }
}
