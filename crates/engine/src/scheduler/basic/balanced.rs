// Rebuild slice 11: the old `LoadBalancedScheduler` (the earliest-free instrument by a booking
// timestamp, which is fcfs with a different idle tie-break) is deleted; [`balanced`] is least
// work left.

use crate::scheduler::{compose, Routed};

/// Least-Work-Left routing (Harchol-Balter, Performance Modeling and Design of Computer Systems,
/// 2013, ch. 24; Winston 1977). A ready step joins the instrument that will hold the LEAST WORK
/// once it is there: the minutes left of the step in service (or of a repair), plus the minutes
/// queued or on their way there, plus this step's own minutes ON THAT INSTRUMENT. Transit is not
/// work and is ignored, so a far, idle instrument beats a near, busy one. A plate that has not
/// reached an instrument adds no work to it, except a plate already ROUTED there and travelling,
/// which counts (it is committed). Ties go to the lowest instrument id; the discipline is FIFO.
///
/// On identical instruments with equal transit it picks what fcfs picks; it separates from fcfs
/// where instruments differ in speed or distance (stated).
pub fn balanced() -> Routed {
    Routed { name: "balanced", route: compose::least_work }
}
