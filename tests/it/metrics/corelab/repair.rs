//! Failures through the core, continued (split from `failure.rs`, which it would have pushed past
//! the file limit; the tests moved unchanged): a failure with the whole class down, and a week of
//! failing services under the four fair-share rules.

use super::failure::{incubated_at, INC1, INC2};
use super::fleet::Failing;
use super::lab::{chain, lab, run_on, scenario, CENTRIFUGE, STORE};
use simlab::engine::core::NodeId;
use simlab::paths::Busy;
use simlab::scheduler::{Init, RouteCtx, Scheduler, Session};
use rand::RngCore;

/// Routes a step back to where the plate stands when that is a candidate, else to the first
/// candidate: after a failure with the whole class down, the instrument that just failed it,
/// whatever its repair time. The decision under test is the engine's, not this.
#[derive(Clone)]
struct Stay;

impl Scheduler for Stay {
    fn name(&self) -> &'static str {
        "stay"
    }
    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(Stay)
    }
}

impl Session for Stay {
    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        let here = ctx.candidates.iter().find(|c| c.node == ctx.origin);
        here.unwrap_or(&ctx.candidates[0]).node
    }
}

/// The whole class down, unequal repairs (rebuild slice 5b's decision): work waiting at a
/// still-down instrument is offered again at the FIRST repair in its class. Downtime 200. Inc1
/// fails E0 at 3 (down until 203), so E0 goes to Inc2 and incubates 3-103; E1 (at 6) and E2 (at
/// 9) queue there behind it. At 103 Inc2 fails E1 (down until 303): every instrument is down, and
/// the rule keeps E1 and E2 at Inc2, the later repair. At 203 Inc1 is repaired and they are
/// offered again: E1 incubates on Inc1 203-303 and E2 303-403. Without the re-offer they would
/// wait for Inc2 until 303.
#[test]
fn the_first_repair_in_a_class_takes_the_work_waiting_at_a_still_down_one() {
    let lab = lab(&[STORE, CENTRIFUGE, ("Inc1", "single", "long", 5.0), ("Inc2", "single", "long", 5.0)]);
    let mut s = scenario(&lab, (0..3).map(|_| chain(0.0, &[("Single/Long", 100.0)], None)).collect());
    s.1.downtime = 200.0;
    let mut busy = Busy::new(4);
    let mut devices = Failing::each(&mut busy, vec![(INC1, 1), (INC2, 2)]);
    let r = run_on(&Stay, s, &mut devices);
    assert_eq!(incubated_at(&r, 0), (INC2, 3.0), "precondition: E0 incubates on Inc2 after Inc1 fails it");
    assert_eq!((incubated_at(&r, 1), incubated_at(&r, 2)), ((INC1, 203.0), (INC1, 303.0)));
    super::lab::assert_sane(&r);
}

/// The four fair-share rules keep a book of what is queued at each instrument (rebuild slice 8),
/// so a week in which a third of the services fail, moving whole queues, must still finish every
/// experiment: a tag or backlog count left behind by a moved entry would panic a pick or stall
/// the ledger.
#[test]
fn the_share_rules_finish_a_week_in_which_services_fail() {
    use simlab::demand::generate;
    use simlab::graph::Graph;
    use simlab::parameters::Parameters;
    use simlab::scheduler::{inputs, Cfs, Lottery, Stride, Wfq};
    let rules: [Box<dyn Scheduler>; 4] = [Box::new(Lottery), Box::new(Stride), Box::new(Cfs), Box::new(Wfq)];
    let base = Parameters { bpa_num: 2, ipb_num: 6, total_experiments: 80, samples_max: 3, steps_max: 3, fail_rate: 0.3, downtime: 30.0, ..crate::harness::round_the_clock() };
    for rule in rules {
        let (params, _) = inputs::supply_for(rule.needs(), &base);
        let s = (Graph::build(&params), params.clone(), generate(&params, 5));
        let r = super::lab::run_local(rule.as_ref(), s);
        super::lab::assert_sane(&r);
        assert_eq!(r.results.completed, 80, "{} left work unfinished", rule.name());
    }
}
