//! S-64: one engine, two transports, the SAME numbers. At `fail_rate = 0` a `cloud`
//! run over a perfect fleet must agree with a `local` run exactly — same throughput,
//! same visit count, same completion order, and (asserted here as well, because it is
//! free) the same aggregate metrics to the last bit. Zero tolerance: any tolerance
//! would hide the divergences this file exists to catch, and it has already caught two.
//!
//! **The fixture is integer-timed on purpose.** A device reports RFC3339 stamps, so
//! the wire's resolution is one millisecond — at `--time-factor 1000` that is 0.001
//! simulated minutes. Every timing here (`b2b_time`, `i2i_time`, the four processing
//! constants, `STAGING_TIME`, the rounded arrival times) is a whole minute, so every
//! value in the run is exactly representable and "exact" is literal. Fractional-minute
//! timings would lose up to half a millisecond per visit ON THE WIRE — a stamp
//! resolution ceiling, not a model difference. That is S-65's business, not this
//! file's: it compares distributions, where the loss is inside the noise it reports.
//!
//! What this harness caught, fixed rather than tolerated: `Cloud::fails` spent no rng,
//! while `Local`'s `gen_bool(0.0)` spends one `u64` per reroutable visit, so the two
//! walks diverged at the first failure check and nothing downstream lined up. The draw
//! is the walk's; only the ANSWER is the device's. Reverting that fix fails the cloud
//! test below — measured, not assumed.
//!
//! The other S-64 change is NOT pinned here, and the difference is worth knowing:
//! `Cloud::dispatch` booked `[arrival, departure)` rather than the work window
//! `[arrival + idle, departure)`. It is a real fix — a calendar that marks a device busy
//! while it is demonstrably queueing lies to the 30 schedulers that rank on it — but it
//! is invisible to a whole-run comparison, because the host's calendar under `cloud`
//! feeds only `peek` and the ranks, and both bookings end at the same `departure`, so
//! `free_at` is identical. Only gap-filling differs. It is pinned where it is observable,
//! on `booked_minutes` in `transport::cloudport`'s own tests.
//!
//! Run it: `cargo test --features cloud --test equivalence`. Without the feature there
//! is no `Cloud` to compare against and only the determinism premise below is checked.

use simlab::demand::{self, DemandEvent};
use simlab::distributions::TimingDistribution;
use simlab::engine::{Results, run_with_devices};
use simlab::graph::Graph;
use simlab::parameters::Parameters;
use simlab::paths::Busy;
use simlab::scheduler::from_name;
use simlab::transport::{Clock, Local, Real, Virtual};

#[cfg(feature = "cloud")]
mod fleet;
#[cfg(feature = "cloud")]
mod spread;

const SEED: u64 = 20_260_827;

/// A whole-minute facility, small enough that the wire cost is under a second and tight
/// enough to CONTEND: 2 benches x 4 instruments, 30 experiments of 3 samples x 3 steps
/// over 300 minutes. Contention is the point — a fixture with idle instruments compares
/// two transports that never had to queue, and the equivalence would be free.
/// `a_cloud_run_over_a_perfect_fleet_is_the_local_run_exactly` asserts the
/// queueing is really there, so a later edit cannot quietly make this vacuous.
fn fixture() -> (Parameters, Vec<DemandEvent>) {
    at(0.0, SEED)
}

/// The same fixture at a chosen failure rate and seed — what S-65's repeated runs vary.
fn at(rate: f64, seed: u64) -> (Parameters, Vec<DemandEvent>) {
    let params = Parameters {
        bpa_num: 2,
        ipb_num: 4,
        b2b_time: 6.0,
        i2i_time: 2.0,
        single_short_time: TimingDistribution::constant(5.0),
        single_long_time: TimingDistribution::constant(20.0),
        multi_short_time: TimingDistribution::constant(10.0),
        multi_long_time: TimingDistribution::constant(15.0),
        fail_rate: rate,
        trash_probability: 0.0,
        total_experiments: 30,
        sim_duration: Some(300.0),
        samples: 3,
        steps: 3,
        samples_min: 3,
        samples_max: 3,
        steps_min: 3,
        steps_max: 3,
        // Round the clock: the two transports are compared, not the staffed hours.
        open_hour: 0.0,
        close_hour: 24.0,
        ..Default::default()
    };
    let mut events = demand::generate(&params, seed);
    // The only fractional quantity a default run has left: arrivals land wherever the
    // curve sampler puts them. Rounded ONCE, and both transports get the same events.
    for e in &mut events {
        e.time = e.time.round();
    }
    (params, events)
}

fn local(params: &Parameters, graph: &Graph, events: &[DemandEvent]) -> Results {
    seeded_local(params, graph, events, SEED)
}

fn seeded_local(params: &Parameters, graph: &Graph, events: &[DemandEvent], seed: u64) -> Results {
    let mut busy = Busy::new(graph.nodes.len());
    let mut devices = Local::new(&mut busy);
    let mut clock: Box<dyn Clock> = Box::new(Virtual::default());
    let sched = from_name(&params.scheduler_type);
    run_with_devices(graph, params, events, seed, sched.as_ref(), clock.as_mut(), &mut devices)
}

/// Total visits over every dot of every experiment — the complexity denominator, as
/// an integer rather than the reported mean, so a difference cannot round away.
fn visits(r: &Results) -> usize {
    r.experiments.iter().flat_map(|e| &e.path.dots).map(|d| d.steps.len()).sum()
}

/// Who finished, in the order they finished. Ties break on `experiment_id` so the
/// comparison is of the ORDER and never of a sort's stability.
fn order(r: &Results) -> Vec<(usize, f64)> {
    let mut done: Vec<_> =
        r.experiments.iter().map(|e| (e.path.experiment_id, e.finish)).collect();
    done.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    done
}

/// The premise the equivalence rests on, and the only assertion a build without the
/// `cloud` feature can make: the same seed over the same events is the same run. If
/// this fails, nothing below means anything.
#[test]
fn a_local_run_is_reproducible_at_one_seed() {
    let (params, events) = fixture();
    let graph = Graph::build(&params);

    let (first, again) = (local(&params, &graph, &events), local(&params, &graph, &events));

    assert_eq!(first.completed, again.completed);
    assert_eq!(visits(&first), visits(&again));
    assert_eq!(order(&first), order(&again));
    assert_eq!(first.avg_time, again.avg_time, "the same seed drifted");
}

/// The same run on the `Real` clock, which sleeps `factor` real milliseconds per
/// simulated minute and is otherwise `Virtual`.
fn paced(params: &Parameters, graph: &Graph, events: &[DemandEvent], factor: f64) -> Results {
    let mut busy = Busy::new(graph.nodes.len());
    let mut devices = Local::new(&mut busy);
    let mut clock: Box<dyn Clock> = Box::new(Real::new(factor));
    let sched = from_name(&params.scheduler_type);
    run_with_devices(graph, params, events, SEED, sched.as_ref(), clock.as_mut(), &mut devices)
}

/// S-99: the wall PACES a `Real` run, it does not decide what has arrived. `now()` used
/// to return `start.elapsed() / time_factor`, so every millisecond the process spent
/// outside `advance_to` moved admission forward — and at `--time-factor 1` a millisecond
/// IS a simulated minute, so a few HTTP round trips per operation walked `enqueue_arrived`
/// past the last arrival and admitted the whole demand curve in one tick. Sleeping before
/// the run is the sharpest form of it, because the clock's origin is its construction: a
/// fleet bring-up alone (measured at 15 s) was a simulated fortnight of admission.
///
/// The 350 ms is chosen to exceed the fixture's 300-minute window at 1 ms per minute, so
/// pre-fix the FIRST tick admitted all 30 arrivals — the whole curve at once, which is
/// the failure this pins. Post-fix the two runs are equal exactly, on any machine.
#[test]
fn a_real_clock_admits_on_the_schedule_not_on_the_wall() {
    let (params, events) = fixture();
    let graph = Graph::build(&params);
    std::thread::sleep(std::time::Duration::from_millis(350));

    let (here, there) = (local(&params, &graph, &events), paced(&params, &graph, &events, 1.0));

    assert_eq!(order(&there), order(&here), "the wall reordered admission");
    assert_eq!(there.avg_backlog_time, here.avg_backlog_time, "a batch admission's backlog");
    assert_eq!(there.avg_time, here.avg_time, "avg_time");
}

#[cfg(feature = "cloud")]
fn cloud(params: &Parameters, graph: &Graph, events: &[DemandEvent]) -> Results {
    over(fleet::honest(graph.nodes.len()), params, graph, events, SEED)
}

/// A run over a fleet the caller brought — `honest` here, `fallible` in `spread`.
#[cfg(feature = "cloud")]
fn over(
    url: String, params: &Parameters, graph: &Graph, events: &[DemandEvent], seed: u64,
) -> Results {
    use simlab::transport::Cloud;
    let mut devices = Cloud::new(url, "wf", graph).since(fleet::epoch(), fleet::FACTOR);
    let mut clock: Box<dyn Clock> = Box::new(Virtual::default());
    let sched = from_name(&params.scheduler_type);
    let out =
        run_with_devices(graph, params, events, seed, sched.as_ref(), clock.as_mut(), &mut devices);
    assert!(devices.failure().is_none(), "the fleet errored: {:?}", devices.failure());
    assert!(devices.submitted() > 0, "nothing reached the wire; this is not a cloud run");
    out
}

/// Throughput, visits and completion order, and then the aggregates bit for bit: they
/// are ratios of the same integers computed by the same code, so anything less than
/// equality is a divergence upstream. One test, one cloud run (it was two tests that
/// each paid for the same run).
#[cfg(feature = "cloud")]
#[test]
fn a_cloud_run_over_a_perfect_fleet_is_the_local_run_exactly() {
    let (params, events) = fixture();
    let graph = Graph::build(&params);

    let (here, there) = (local(&params, &graph, &events), cloud(&params, &graph, &events));

    assert_eq!((there.total, there.completed), (here.total, here.completed), "throughput");
    assert_eq!(visits(&there), visits(&here), "visit count");
    assert_eq!(order(&there), order(&here), "completion order");
    assert_eq!(there.rerouted, 0, "a fleet at fail_rate 0 rerouted");
    assert!(here.avg_idle_time > 0.0, "the fixture stopped contending; the equivalence is free");
    assert_eq!(there.avg_time, here.avg_time, "avg_time");
    assert_eq!(there.avg_idle_time, here.avg_idle_time, "avg_idle_time");
    assert_eq!(there.avg_backlog_time, here.avg_backlog_time, "avg_backlog_time");
    assert_eq!(there.execution_efficiency, here.execution_efficiency, "execution_efficiency");
    assert_eq!(there.facility_utilization, here.facility_utilization, "facility_utilization");
    assert_eq!(there.avg_complexity, here.avg_complexity, "avg_complexity");
    assert_eq!(there.sim_span, here.sim_span, "sim_span");
}
