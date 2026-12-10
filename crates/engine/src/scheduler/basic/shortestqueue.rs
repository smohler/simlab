// Rebuild slice 11: the old `ShortestQueueScheduler` (a 0/1 "anything booked" flag) is deleted;
// [`shortestqueue`] counts the plates present.

use crate::scheduler::{compose, Routed};

/// Join-the-Shortest-Queue (Winston, "Optimality of the shortest line discipline", J. Appl.
/// Prob. 1977; Harchol-Balter 2013, ch. 24). A ready step joins the instrument with the FEWEST
/// plates present: those queued, the one in service, and any already routed there and
/// travelling; a Multi instrument's group counts each of its plates. Speed is deliberately
/// ignored. Ties go to the instrument with the least work left (as balanced reads it), then to
/// the lowest id; the discipline is FIFO.
pub fn shortestqueue() -> Routed {
    Routed { name: "shortestqueue", route: compose::fewest_jobs }
}
