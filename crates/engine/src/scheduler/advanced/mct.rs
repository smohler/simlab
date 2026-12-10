// Rebuild slice 11: the old `MCTScheduler` (the earliest-free instrument plus the distance from
// whichever instrument ANY experiment was last given, with a per-class constant for the duration,
// i.e. opportunistic load balancing) is deleted; [`mct`] is minimum completion time.

use crate::scheduler::{compose, Routed};

/// Minimum Completion Time in immediate mode (Armstrong, Hensgen and Kidd 1998, SmartNet; Braun
/// et al., JPDC 61(6), 2001). Tasks are taken in arrival order and each goes to the machine that
/// minimises its completion time `CT = ready(m) + ETC(t, m)`. In the lab, a ready step goes to
/// the instrument of least earliest FINISH: the later of the plate's arrival (its trip from where
/// it stands) and the end of everything ahead there, plus THAT instrument's own minutes for the
/// step. So it waits for a busy fast instrument when that still finishes sooner than an idle slow
/// one, and it prices the journey. Ties go to the lowest id; the discipline is FIFO (the textbook
/// rule reorders nothing).
///
/// On identical instruments with equal transit it picks what fcfs picks (stated).
pub fn mct() -> Routed {
    Routed { name: "mct", route: compose::eft }
}
