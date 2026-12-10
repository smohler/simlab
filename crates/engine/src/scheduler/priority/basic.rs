// Rebuild slice 9: the old `PriorityScheduler` (highest priority at storage admission only, the
// instruments serving in booking order) is deleted; the event core runs [`priority`] below.

use super::super::inputs::{Input, Need};
use crate::engine::core::{Entry, ExpView};
use crate::scheduler::compose;
use crate::scheduler::keyed::{Dir, Keyed};

/// Non-preemptive priority scheduling (Silberschatz, Galvin and Gagne, Operating System
/// Concepts 10e, sec. 5.3.4; Liu, Real-Time Systems, ch. 4-6). Whenever an instrument frees it
/// serves the waiting plate whose experiment has the HIGHEST priority, at EVERY instrument (the
/// Store and the measurement instruments included, so a plate carries its experiment's priority
/// on each visit), and storage admits the highest-priority experiment waiting. Equal priorities
/// go first-come first-served (Q2). A step already running is never interrupted, so a late urgent
/// plate waits for the step in progress and then goes next. Higher means more urgent.
///
/// Routing is the neutral default (earliest start). Priority is a label the person declares
/// (`priority` in an experiment file, refused by name when an experiment lacks it) or a generated
/// run draws. Stateless; there is no aging, so a steady stream of urgent work can starve the
/// rest, which is the textbook rule's known weakness.
pub fn priority() -> Keyed {
    Keyed {
        name: "priority",
        pick: |_: &Entry, v: &ExpView, _| level(v),
        admit: |v: &ExpView, _| level(v),
        dir: Dir::Max,
        route: compose::neutral,
        needs: &[(Input::Priority, Need::Every)],
    }
}

fn level(v: &ExpView) -> f64 {
    f64::from(v.priority.unwrap_or(0))
}
