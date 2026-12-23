//! coffman: Coffman-Graham (Coffman and Graham 1972, "Optimal scheduling for two-processor
//! systems", Acta Informatica 1:200-213). Unit-time tasks under a precedence DAG on m
//! identical processors. Phase 1 labels the tasks (sinks first; each next label to the task
//! whose decreasing sequence of successor labels is lexicographically smallest). Phase 2
//! is list scheduling: whenever a processor is free, start the READY task with the highest
//! label. Optimal makespan for m = 2; <= (2 - 2/m) OPT in general. A task's label grows with
//! its remaining chain, so a long dependency chain starts before independent short work
//! (Hu's level rule, 1961, which CG refines with the lexicographic tie-break).
//!
//! Lab mapping and assumptions (stated, as the audit asks):
//! - tasks = the steps of every experiment present, as one DAG; processors = the
//!   instruments of one class, ASSUMED IDENTICAL: here `SpinA`/`SpinB`, same class, same
//!   10-min time, zero transit; each serves one plate group at a time (checked, Q7);
//! - unit time = every contested step takes the centrifuge's own 10 min;
//! - two non-unit blockers only set the instant both processors free; they are already
//!   running at every decision the test inspects (non-preemptive);
//! - placement: a chain step goes to a free twin, so the Q3 storage detour (consecutive
//!   steps on the SAME instrument) never applies while the other twin is free.
//!
//! Today (audit, group `length`): no labelling and no list scheduling; coffman admits the
//! experiment with the deepest DAG first (all admitted at once here, so first-come) and
//! routes by argmin(busy).

use super::{assert_serial, run, steps_at};
use crate::harness::chain;
use simlab::report::schedule::Row;

/// Blockers E0 (104 min) and E1 (100 min) free `SpinA`/`SpinB` together at 108. Then four
/// independent unit jobs E2-E5 (submitted 10, 20, 30, 40) and a four-step unit chain E6
/// (submitted 50), all waiting by 108.
fn chain_behind_singletons() -> Vec<serde_json::Value> {
    let mut v = vec![chain(0.0, &[("Multi/Short", 104.0)]), chain(0.0, &[("Multi/Short", 100.0)])];
    v.extend([10.0, 20.0, 30.0, 40.0].map(|t| chain(t, &[("Multi/Short", 0.0)])));
    v.push(chain(50.0, &[("Multi/Short", 0.0); 4]));
    v
}

fn spin_steps(r: &crate::harness::Run) -> Vec<&Row> {
    let mut v = [steps_at(r, "SpinA"), steps_at(r, "SpinB")].concat();
    v.sort_by(|a, b| a.start.total_cmp(&b.start));
    v
}

/// Highest label first: the long chain starts before independent unit work, and the
/// makespan is CG's (optimal, m = 2).
///
/// By hand: labels rise with remaining chain length, so the chain's head (4 spin steps
/// to go) outranks every singleton (1 to go). At 108 both twins free: chain step 1 on one,
/// a singleton on the other; at 118 chain step 2 (ready at 118, highest label) and the
/// next singleton; 128 and 138 likewise. Eight unit tasks on two processors from 108:
/// the spin work ends at 108 + 4 x 10 = 148, which is optimal (chain length 4 = work/2).
///
/// Today: FIFO. The singletons run 108-128 and the chain only 128-168 (makespan 168).
#[test]
fn the_long_chain_starts_first_and_the_makespan_is_optimal() {
    let r = run("coffman", chain_behind_singletons());
    assert_serial(&r, "SpinA");
    assert_serial(&r, "SpinB");
    let steps = spin_steps(&r);
    let blockers: Vec<f64> = steps.iter().filter(|v| v.experiment_id < 2).map(|v| v.end).collect();
    assert_eq!(blockers, [108.0, 108.0], "precondition: both centrifuges free at 108");
    let late = steps.iter().find(|v| (2..6).contains(&v.experiment_id) && v.arrive > 108.0);
    assert!(late.is_none(), "precondition: every singleton waits at 108: {late:?}");
    let head = steps.iter().find(|v| v.experiment_id == 6).expect("the chain ran");
    assert!(head.arrive <= 108.0, "precondition: the chain's head waits at 108");
    assert_eq!(head.start, 108.0, "Coffman-Graham: at the first free instant the highest-label ready task (the chain head) starts");
    let makespan = steps.iter().map(|v| v.end).fold(0.0, f64::max);
    assert_eq!(makespan, 148.0, "Coffman-Graham is optimal on two identical processors: the unit work ends at 148");
}

/// List scheduling by label, at every free instant: no singleton starts while a chain step
/// (a higher label) is ready and waiting.
///
/// Same scenario and hand-worked schedule as above: chain steps start at 108, 118, 128,
/// 138, each the moment it is ready, with a singleton beside it.
///
/// Today: singletons E2-E5 start at 108 and 118 while the chain head waits from 54.
#[test]
fn no_lower_label_starts_while_a_chain_step_waits() {
    let r = run("coffman", chain_behind_singletons());
    assert_serial(&r, "SpinA");
    assert_serial(&r, "SpinB");
    let steps = spin_steps(&r);
    let chain: Vec<&&Row> = steps.iter().filter(|v| v.experiment_id == 6).collect();
    assert_eq!(chain.len(), 4, "precondition: the chain ran four spin steps");
    for s in steps.iter().filter(|v| (2..6).contains(&v.experiment_id)) {
        let blocked = chain.iter().find(|c| c.arrive <= s.start && s.start < c.start);
        assert!(blocked.is_none(), "CG list scheduling: singleton E{} started at {} while a chain step waited (ready {:?})", s.experiment_id, s.start, blocked.map(|c| c.arrive));
    }
}
