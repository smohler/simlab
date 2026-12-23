//! ldr, lasting-delay routing: queues in prw's order; a ready step goes to the candidate of
//! least `max(own finish, the bound its experiment's other entries set) + sum over the entries it
//! delays of delay x reach x persistence` (`scheduler/priced/ldr.rs`). The reductions of the cost,
//! the reach factor and the overtaking rate are worked by hand in `scheduler/priced/ldrtests.rs`;
//! here, through the full engine, the reduction to earliest start.

use super::{chain, run, timetable};
use super::ewr::TWIN;

/// Equal minutes and equal keys: twelve identical one-plate experiments, one 30-minute Multi/Short
/// step each, all submitted at 0. A routed step has no other entry out (one plate), and every
/// entry waiting at a centrifuge has its key, so it is inserted behind all of them and delays none:
/// the cost is its finish after all the work there, which is earliest start (no transit; the
/// times are constant, so the rest of a service is read exactly). prw routes by earliest start in
/// the same order, so ldr's timetable is prw's; fcfs's differs, and both centrifuges are used.
#[test]
fn with_equal_minutes_and_keys_it_routes_as_earliest_start() {
    let jobs = || (0..12).map(|_| chain(0.0, &[("Multi/Short", 30.0)])).collect::<Vec<_>>();
    let (prw, fcfs) = (run("prw", TWIN, jobs()), run("fcfs", TWIN, jobs()));
    assert_ne!(timetable(&prw), timetable(&fcfs), "precondition: the queue order changes this week");
    assert!(!prw.at("SpinA").is_empty() && !prw.at("SpinB").is_empty(), "precondition: routing has a choice");
    assert_eq!(timetable(&run("ldr", TWIN, jobs())), timetable(&prw), "ldr with equal minutes and keys must route as earliest start");
}
