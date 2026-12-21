//! DMS, Deadline-Monotonic Scheduling (Leung & Whitehead, *Performance Evaluation* 2(4),
//! 1982; Audsley, Burns, Richardson & Wellings 1991). Fixed-priority scheduling: each task's
//! static priority is ordered by its RELATIVE deadline D (deadline minus release), shortest
//! first, and at each scheduling point the highest-priority ready job runs. Because the
//! priority is static, a job that has waited long with a large D still loses to a fresh job
//! with a smaller D, even when the old job's ABSOLUTE deadline is the earlier one: that is
//! exactly where DMS and EDF part.
//!
//! Lab adaptation (stated, not in the paper): a one-shot experiment is a single-job sporadic
//! task whose D is its own `deadline - submit_time`; an instrument is a processor; preemption
//! happens only between steps, a running step is never interrupted.
//!
//! Today dms orders storage admission by D and nothing else (audit P1); at an instrument the
//! first to book wins, so on any run without an admission backlog it is fcfs (dm.json).

use super::{INC, LAB, blocker_frees, due, visit, waiting_at};
use crate::harness::{chain, file, run};

/// The blocker and the three jobs of the table below, in submit order (ids = file order).
fn jobs() -> String {
    file(vec![
        due(chain(0.0, &[("Single/Long", 100.0)]), 5000.0),
        due(chain(10.0, &[("Single/Long", 20.0)]), 310.0),
        due(chain(20.0, &[("Single/Long", 20.0)]), 340.0),
        due(chain(80.0, &[("Single/Long", 20.0)]), 360.0),
    ])
}

/// Scenario, on [`LAB`]. Experiment 0 is a blocker (submit 0, one 100-min incubate, due 5000,
/// D = 5000): retrieve 0-4, Incubator 4.5-104.5. Then three 20-min incubate jobs:
///
/// | exp | submit | due | D   | at the Incubator |
/// |-----|--------|-----|-----|------------------|
/// | 1   | 10     | 310 | 300 | 14.5             |
/// | 2   | 20     | 340 | 320 | 24.5             |
/// | 3   | 80     | 360 | 280 | 84.5             |
///
/// Arrival order and absolute-deadline order are both 1, 2, 3 (so FIFO and EDF both give
/// 1, 2, 3); relative-deadline order is 3 (280), 1 (300), 2 (320).
///
/// By hand (DMS at each Incubator-free instant): at 104.5 the waiting visits are 1, 2, 3 and
/// the blocker's measurement (D 5000); exp 3 has the smallest D and incubates 104.5-124.5.
/// Its own measurement (D 280) goes next whenever it is ready, then exp 1 (300), then exp 2
/// (320), the blocker's measurement last. Whatever happens to the measurements, the three
/// jobs' incubate visits start in the order 3, 1, 2, with exp 3 starting at 104.5.
///
/// Today: the blocker's measurement at 104.5, then 1 at 114.5, 2 at 144.5, 3 at 174.5:
/// booking order.
#[test]
fn the_shortest_relative_deadline_goes_first_even_with_a_later_absolute_deadline() {
    let r = run("dms", LAB, &jobs());
    let t = blocker_frees(&r);
    assert_eq!(t, 104.5, "precondition: the blocker frees the Incubator at 104.5");
    waiting_at(&r, &[1, 2, 3], t);
    let mut order = [1, 2, 3];
    order.sort_by(|&a, &b| visit(&r, a, INC, 0).start.total_cmp(&visit(&r, b, INC, 0).start));
    let first = visit(&r, 3, INC, 0).start;
    assert_eq!((order, first), ([3, 1, 2], t), "DMS: static priority by relative deadline (280 < 300 < 320) orders the Incubator 3, 1, 2 from {t}; got order {order:?}, exp 3 starting at {first}");
}
