//! What a timetable says its day will take ([`Problem::planned_ends`]): each experiment's last planned
//! end, read off the planned starts and the operations' minutes on the instruments the plan
//! names. The engine sets these beside what happened (`Results::plan`).

use crate::problem::Problem;
use crate::timetable::{Timetable, Visit};
use std::collections::BTreeMap;

impl Problem {
    /// Each experiment's last planned end, by experiment id: the latest `start + minutes` over its
    /// entries. `None` when `t` does not satisfy this problem ([`Problem::check`]: a plan of
    /// another day) or an entry has no planned start. A park, which no problem names, is passed
    /// over.
    pub fn planned_ends(&self, t: &Timetable) -> Option<BTreeMap<usize, f64>> {
        self.check(t).ok()?;
        let index = self.index();
        let mut ends: BTreeMap<usize, f64> = BTreeMap::new();
        for (&n, seq) in &t.sequences {
            for p in seq.iter().filter(|p| p.key.visit != Visit::Park) {
                let end = p.start? + self.ops[index[&p.key]].minutes(n)?;
                let last = ends.entry(p.key.exp).or_insert(end);
                *last = last.max(end);
            }
        }
        Some(ends)
    }
}
