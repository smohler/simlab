//! ucf: unblock, then cheapest first (`scheduler/carrier/ucf.rs`).

use super::{chain, run, run_rule, starts};
use rand::RngCore;
use simlab::engine::core::NodeId;
use simlab::scheduler::{srtf, ucf, AdmitCtx, CarryCtx, Init, PickCtx, Scheduler, Session};
use std::sync::{Arc, Mutex};

/// Bench A: the Store. Bench B: `Prep` (multi, 2 min, any number may wait) and `Inc` (single,
/// 5 min, a stack of 0). Transit 1 min within a bench, 3 between. An arm serves bench B only and
/// starts at Prep; one person serves both and starts at the Store. Four experiments at 0, each a
/// plate that is prepped 2 min, then incubated 5 min.
const LAB: &str = r#"
[lab]
name = "ucf"
[transit]
within_bench = 1.0
between_benches = 3.0
[[carrier]]
name = "Arm"
kind = "robot"
count = 1
benches = ["B"]
[[carrier]]
name = "Tech"
kind = "person"
count = 1
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Bin", capacity = "trash" },
]
[[bench]]
name = "B"
instruments = [
  { name = "Prep", capacity = "multi", duration = "short", processing_time = 2.0 },
  { name = "Inc", capacity = "single", duration = "long", processing_time = 5.0, stack = 0 },
]
"#;

fn week() -> Vec<serde_json::Value> {
    vec![chain(&[("liquid", 2.0), ("incubate", 5.0)]); 4]
}

/// The arm's minutes holding plates at doors.
fn arm_holding(r: &crate::harness::Run) -> f64 {
    r.results.carriers.as_ref().expect("carriers").kinds[0].holding_minutes
}

/// The move that empties a blocked instrument at whose door a unit holds goes first. Worked by
/// hand, the same for srtf and ucf until 18: retrievals 0-3, 3-6, 6-9, 9-12. The person carries
/// E0 to Prep (3-6, served 6-8) and E1 (6-12, served 12-14); the arm takes E0 to Inc at 9 (served
/// 9-14). At 12 the person takes E2 (12-18, served 18-20; E3, asked at 12 too, costs the same and
/// is younger). At 14 E0 is finished inside Inc and its return needs the person, who is away; the
/// arm takes E1 from Prep and reaches Inc at 16, which is blocked: it HOLDS E1 at the door. No
/// swap: the arm cannot carry E0 home to bench A.
///
/// At 18 the person, free at Prep, can take E3 (Store to Prep, asked at 12) or E0's return (Inc to
/// the Store, asked at 14). srtf's order, the oldest, takes E3: Prep at 24, where E2 waits inside;
/// then E0's return: the person reaches Inc at 25, E0 leaves, E1 goes in and starts at 25, the arm
/// held 16-25, and E0 is back in the Store at 28. ucf takes E0's return first, since it empties
/// Inc and lets in the plate the arm holds: the person reaches Inc at 19, E1 starts at 19, the arm
/// held 16-19, and E0 is back in the Store at 22.
#[test]
fn the_move_that_unblocks_a_held_door_goes_first() {
    let (oldest, ucf) = (run("srtf", LAB, week()), run("ucf", LAB, week()));
    assert_eq!(&starts(&oldest, "Prep")[..3], [(0, 6.0), (1, 12.0), (2, 18.0)], "the shared start");
    assert_eq!(&starts(&ucf, "Prep")[..3], [(0, 6.0), (1, 12.0), (2, 18.0)], "the shared start");
    assert_eq!(&starts(&oldest, "Inc")[..2], [(0, 9.0), (1, 25.0)]);
    assert_eq!(&starts(&ucf, "Inc")[..2], [(0, 9.0), (1, 19.0)]);
    let home = |r: &crate::harness::Run| r.rows.iter().filter(|x| x.experiment_id == 0 && x.instrument.as_deref() == Some("Store")).map(|x| x.start).fold(0.0, f64::max);
    assert_eq!((home(&oldest), home(&ucf)), (28.0, 22.0), "E0's return");
    assert!(arm_holding(&ucf) < arm_holding(&oldest), "the arm is released sooner");
}

/// When, which experiment, where to, and ucf's cost: one move offered to the rule.
type Offer = (f64, usize, NodeId, f64);

/// srtf's order with the carriers' oldest-first, writing down ucf's cost of every move offered.
#[derive(Clone, Default)]
struct Costs(Arc<Mutex<Vec<Offer>>>);

impl Scheduler for Costs {
    fn name(&self) -> &'static str {
        "costs"
    }
    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(self.clone())
    }
}

impl Session for Costs {
    fn pick(&self, ctx: &PickCtx, rng: &mut dyn RngCore) -> usize {
        srtf().pick(ctx, rng)
    }
    fn admit(&self, ctx: &AdmitCtx, rng: &mut dyn RngCore) -> usize {
        srtf().admit(ctx, rng)
    }
    fn carry(&self, ctx: &CarryCtx) -> usize {
        let mut log = self.0.lock().unwrap();
        log.extend(ctx.moves.iter().map(|m| (ctx.now, m.exp, m.to, ucf::cost(m, ctx))));
        0
    }
}

/// A blocked destination raises a move's cost by the pickup estimate. In the timeline above under
/// srtf's order, at 24 the person stands at Prep, free, and two moves wait: E0's return and E2,
/// finished inside Prep, to Inc. Inc is blocked (E0 is inside until 25) and the arm holds E1 at its
/// door, so a plate brought now would wait. E2's cost: the legs are 0 + 1; Inc could take it at
/// 34, that is 24, plus 0 (nothing in service), plus 5 (the pickup estimate, for E0 inside), plus
/// 5 (E1, queued at the door, with no more work left than E2: both have their 5-minute
/// incubation), so the person would hold it 9 minutes: 10 minutes in all. Without the pickup
/// estimate it would be 5.
#[test]
fn a_blocked_destination_costs_the_pickup_estimate_more() {
    let probe = Costs::default();
    let r = run_rule(&probe, LAB, week());
    assert_eq!(&starts(&r, "Inc")[..2], [(0, 9.0), (1, 25.0)], "srtf's timeline");
    let inc = r.graph.nodes.iter().position(|n| n.name.as_deref() == Some("Inc")).expect("Inc");
    let at_24: Vec<(usize, NodeId, f64)> = probe.0.lock().unwrap().iter().filter(|c| c.0 == 24.0).map(|c| (c.1, c.2, c.3)).collect();
    let e2 = at_24.iter().find(|c| c.0 == 2).expect("E2's move is offered at 24");
    assert_eq!((e2.1, e2.2), (inc, 1.0 + 9.0));
    assert_eq!(ucf::PICKUP_MINUTES, 5.0);
}

/// On a lab without carriers no move waits for one, the engine never asks for a carrier order, and
/// ucf is srtf: a seeded week with failures on the small example lab, the same results.
#[test]
fn without_carriers_ucf_runs_as_srtf() {
    let manifest = lab_manifest::load(std::path::Path::new("labs/small.toml")).expect("the example lab");
    let week = |rule: &str| {
        let mut p = simlab::parameters::Parameters { total_experiments: 120, samples_max: 3, steps_max: 4, fail_rate: 0.05, scheduler_type: rule.to_string(), ..crate::harness::round_the_clock() };
        let (g, events) = simlab::labweek::scenario(&manifest, &mut p, 5).expect("a week");
        let r = simlab::engine::run(&g, &p, &events, 5, simlab::scheduler::from_name(rule).as_ref());
        serde_json::to_string(&r.experiments).expect("serialize")
    };
    assert_eq!(week("ucf"), week("srtf"));
}
