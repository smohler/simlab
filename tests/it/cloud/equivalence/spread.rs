//! S-65: above `--fail-rate 0` the two transports cannot be compared run-for-run, so
//! this compares DISTRIBUTIONS. `local` draws its failures from the walk's rng; a
//! container draws its own, from its own seed, at the moment it executes (behavior 3).
//! Paired seeds therefore fail different tasks at different moments — that is the design,
//! not a defect — and the question left is what agrees ON AVERAGE and what does not.
//!
//! N runs per arm, the mean of each, and a 95% interval on the DIFFERENCE of means. The
//! verdict is the interval: contains 0, the two agree at this rate; excludes 0, something
//! really shifted. Every interval is printed (`--nocapture`) so a failure reads as a
//! measurement rather than an assertion number.
//!
//! **Two things do NOT agree, and each is the port's shape rather than a defect.** Both
//! readings below INVERTED at S-139 and were re-derived at S-160; the numbers this file used
//! to pin are kept beside them, because they are what the new ones are measured against.
//!
//!   - **Cloud records MORE reroutes** — 8.292 vs 13.000, CI [3.340, 6.076] since rebuild slice
//!     4 (10.750 vs 13.833, CI [1.577, 4.589] before it; the counts below are S-160's, and slice
//!     4's are 207 walk draws against 344 refusable operations). It used to
//!     record FEWER (10.75 vs 7.17, CI [-4.90, -2.27]) and for a reason that no longer
//!     exists: a single-sample visit was a `peek`, holding no instrument, so no task went on
//!     the wire and no device could refuse one. S-139 made every visit that HOLDS an
//!     instrument a dispatch, while the walk's own pre-flight draw is still reached from
//!     processing stages alone (`helpers::handle_reroute`, four sites) — never from a
//!     retrieval, a return or a measurement. So `fail_rate` still names a different event per
//!     transport, and local is the under-counter now.
//!     Counted on this fixture at `fail_rate 0`: the walk makes 241 draws and hands the
//!     transport 469 operations (90 retrievals, 90 returns, 289 holds), of which 379 can
//!     record a reroute — a refused RETRIEVAL is waited out and deliberately not recorded
//!     (`paths/visit.rs:146-153`). `rerouted` counts EXPERIMENTS that rerouted at least once
//!     (`engine/runner/metrics.rs:15`), out of 30, so 8.03 rolls per experiment against 12.63
//!     predicts `1 - 0.95^8.03 = 0.338` -> 10.1 and `1 - 0.95^12.63 = 0.477` -> 14.3.
//!   - **Only local pays for the downtime it books.** `Cloud::mark_down` books the HOST's
//!     calendar, which feeds `peek` and the 30 ranks; the device that executes never hears
//!     about it, so a refusal costs cloud a hop and no wait. `Local::mark_down` books the very
//!     calendar `Local::submit` reserves from, so its minutes are real. `avg_time` over the
//!     same 24 runs at three windows: 0 -> 728.2 vs 739.0, 60 -> 749.2 vs 740.3,
//!     600 -> 1357.6 vs 764.6, with reroute counts identical at all three — ~10x the
//!     sensitivity per booked minute. This file used to pin the LEVEL ("cloud runs SHORTER
//!     cycles", 302.2 vs 267.8, CI [-50.3, -18.5]) as a consequence of cloud failing LESS.
//!     That reasoning died with the bullet above, and at the fixture's own `downtime = 60` the
//!     two effects now cancel: CI [-39.3, +21.5], which contains 0. The sensitivity is what is
//!     structural, so it is what is pinned.
//!
//! Both pins fail loudly if that semantics changes, which is the point: S-61 is parked on
//! precisely the question of which event `fail_rate` should name, and this is the evidence.
//!
//! **Rebuild slice 5b (the event core) re-derived all three asymmetries**, licensed by the plan
//! (ENGINE_PLAN 5: slice 5b moves every baseline). The tests below carry the new measurements;
//! the bullets above are the old walk's, kept as the record.
//!
//! | pin | before (slice 4) | after (5b) |
//! |-----|------------------|------------|
//! | reroutes | cloud MORE, `rerouted` 8.29 vs 13.00, CI [3.34, 6.08] | cloud MORE, pinned on `failures`: 9.46 vs 22.88, CI [11.60, 15.23] (`rerouted` saturates: 23.33 vs 25.04 of 30) |
//! | downtime | only LOCAL pays (cloud's refusal books a calendar the device ignores) | BOTH pay: the core's server is down for `downtime` whoever reported it; at 600, 1807.1 vs 3580.0, CI [1397.5, 2148.3] |
//! | exec_eff | cloud LOWER, 63.47 vs 62.14, CI [-2.20, -0.47] | no resolvable shift: 77.37 vs 77.78, CI [-0.13, +0.97] |
//! | exec_eff (2026-11-29 ruling) | no resolvable shift, 77.37 vs 77.78 | cloud LOWER: 14.01 vs 12.22, CI [-2.92, -0.68] |
//!
//! Throughput still agrees exactly, and cycle time at the fixture's own `downtime = 60` still
//! lands inside the noise: 1073.6 vs 1108.8, CI [-66.1, +136.5]. The fixture's levels moved with
//! the engine (`avg_time` ~740 -> ~1074, `exec_eff` ~63 -> ~77): the old walk booked every step
//! ahead of the clock, and the core queues it; `exec_eff` now deducts a converging plate's wait
//! for its siblings and keeps a rerouted job's earlier wait as waiting (both used to be charged
//! as transit).
//!
//! **Rebuild slice 4 added a third**, `exec_eff`: cloud's is now LOWER (63.47 vs 62.14,
//! CI [-2.20, -0.47] over 24 runs, [-1.65, -0.47] over 48), because the reroute gap above
//! widened when every plan began to be drawn at arrival (a converged batch is one local draw)
//! and a cloud refusal costs a hop. The test carries the counts and the matched-rate check.
//!
//! **What this harness could not resolve before slice 4, kept as the record.** `exec_eff` sat at
//! [-0.53, +0.69] over 24 runs — the sign was not even stable across rep counts (positive at
//! 48). It was asserted to CONTAIN 0. This file used to pin it as "cloud is
//! LOWER, 73.7% vs 72.2%", and both that and "the two agree on cycle time" were artifacts
//! of S-92's defect: `experiment_seed` was `seed + id`, so 24 runs at consecutive seeds
//! shared all but a handful of streams and were ~1 run with a fake-tiny variance. Under the
//! OLD code with seeds spaced 1000 apart the reroute pin ALSO failed and `avg_time` shifted
//! by the same 30 min it shifts by now. Twelve reps was never twelve samples.
//!
//! REPS is 24, not 12, because of that: at 12 the reroute interval was [-3.31, +0.15] and
//! flipped verdict on seed spacing alone. 24 runs cost ~13 s and leave a 2.5x margin.
//!
//! `a_real_shift_is_detected` is what makes the agreements mean anything: the same
//! machinery, pointed at a fleet failing 6x as often, must reject. A harness that can
//! only ever say "overlaps" says nothing.

use super::{Results, at, over, seeded_local};
use simlab::graph::Graph;

const REPS: usize = 24;
const RATE: f64 = 0.05;

/// The device's seed is not the host's. Salted, and the salt is the point — behavior 3
/// says the container draws its own luck, so a fleet reusing the walk's seed would be
/// pretending to the exact independence this file measures.
const FLEET_SALT: u64 = 0x0D0E_5EED;

fn seed_of(i: usize) -> u64 {
    super::SEED + i as u64
}

type Arms = (Vec<Results>, Vec<Results>);

/// Both arms, once: N `local` runs and N `cloud` runs at the same rate, so every metric
/// below is read off the same runs instead of re-simulating per metric.
fn arms(rate: f64, fleet_rate: f64) -> Arms {
    arms_over(rate, fleet_rate, None)
}

/// The fixture's own arms, `arms(RATE, RATE)`, computed ONCE for the two tests that read
/// them: they were two independent 48-run computations of the same runs.
fn at_rate() -> &'static Arms {
    static ARMS: std::sync::OnceLock<Arms> = std::sync::OnceLock::new();
    ARMS.get_or_init(|| arms(RATE, RATE))
}

/// The same, with `downtime` overridden — the one parameter the two transports charge
/// differently, and so the only one a caller here needs to vary.
///
/// The reps run in parallel: each has its own stub fleet on its own ephemeral port, and a
/// cloud rep is round-trip bound, so serial reps paid ~2 s per test in socket waits.
fn arms_over(rate: f64, fleet_rate: f64, window: Option<f64>) -> Arms {
    use rayon::prelude::*;
    (0..REPS).into_par_iter().map(|i| rep(rate, fleet_rate, window, i)).unzip()
}

/// One paired rep: the same params and events through `local` and through a fleet.
fn rep(rate: f64, fleet_rate: f64, window: Option<f64>, i: usize) -> (Results, Results) {
    let (mut params, events) = at(rate, seed_of(i));
    if let Some(w) = window {
        params.downtime = w;
    }
    let graph = Graph::build(&params);
    let here = seeded_local(&params, &graph, &events, seed_of(i));
    let url = super::fleet::fallible(graph.nodes.len(), fleet_rate, seed_of(i) ^ FLEET_SALT);
    (here, over(url, &params, &graph, &events, seed_of(i)))
}

fn mean(xs: &[f64]) -> f64 {
    xs.iter().sum::<f64>() / xs.len() as f64
}

/// Sample variance, Bessel-corrected: N here is 12, and dividing by N would understate
/// the spread and make every interval too eager to exclude 0.
fn variance(xs: &[f64]) -> f64 {
    let m = mean(xs);
    xs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (xs.len() - 1) as f64
}

/// 95% interval on `mean(b) - mean(a)`, Welch: the two arms have no reason to share a
/// variance, and one of them (cloud, above 0) is the noisier by construction.
///
/// ponytail: 1.96 is the NORMAL quantile, and at N = 12 per arm Welch's t is nearer 2.07,
/// so the interval is ~5% narrow — very slightly trigger-happy. Deliberate: a t table for
/// one constant buys nothing while no verdict here is marginal (see the printed widths).
/// Reach for one if a future verdict ever lands close to 0.
fn interval(a: &[f64], b: &[f64]) -> (f64, f64) {
    let diff = mean(b) - mean(a);
    let se = (variance(a) / a.len() as f64 + variance(b) / b.len() as f64).sqrt();
    (diff - 1.96 * se, diff + 1.96 * se)
}

/// Report the interval on one metric of both arms, and hand it back for a verdict.
fn on(what: &str, arms: &Arms, of: fn(&Results) -> f64) -> (f64, f64) {
    let (a, b): (Vec<f64>, Vec<f64>) =
        (arms.0.iter().map(of).collect(), arms.1.iter().map(of).collect());
    let (lo, hi) = interval(&a, &b);
    eprintln!(
        "{what}: local {:.3} vs cloud {:.3}, difference 95% CI [{lo:.3}, {hi:.3}] over {REPS} runs",
        mean(&a),
        mean(&b)
    );
    (lo, hi)
}

fn completed(r: &Results) -> f64 {
    r.completed as f64
}

fn rerouted(r: &Results) -> f64 {
    r.rerouted as f64
}

fn failures(r: &Results) -> f64 {
    r.failures.len() as f64
}

fn avg_time(r: &Results) -> f64 {
    r.avg_time
}

fn exec_eff(r: &Results) -> f64 {
    r.execution_efficiency
}

/// What the two transports agree on at one failure rate: what got through and — since S-160 —
/// how long a dot's cycle is. Throughput agrees EXACTLY here, nothing being dropped by either
/// transport, only delayed. Execution efficiency agreed too until rebuild slice 4, and no
/// longer does: [`cloud_execution_efficiency_is_lower_because_it_meets_more_failures`].
///
/// Cycle time is a CANCELLATION, not an agreement, and it is asserted here because containing
/// 0 is the honest claim about it: cloud fails more often (`cloud_records_more_reroutes...`)
/// and pays less per failure (`only_local_pays_for_the_downtime_it_books`), and at the
/// fixture's own `downtime = 60` the two land inside each other's noise. Either mechanism
/// moving on its own breaks this.
#[test]
fn the_two_transports_agree_on_throughput_and_cycle_time() {
    let arms = at_rate();

    let (lo, hi) = on("completed", arms, completed);
    assert!(lo <= 0.0 && hi >= 0.0, "throughput shifted: [{lo}, {hi}]");
    let (lo, hi) = on("avg_time", arms, avg_time);
    assert!(lo <= 0.0 && hi >= 0.0, "cycle time stopped cancelling: [{lo}, {hi}]");
}

/// Execution efficiency: cloud is LOWER since the execution-efficiency ruling (2026-11-29), and
/// the cause is the failure asymmetry pinned next. That ruling starts the clock at the
/// experiment's first plate start and counts every later wait as overhead; before it, a failure
/// that left a pinned storage visit waiting in place cost idle, which `exec_eff` deducted from
/// both terms, and the two transports showed no resolvable shift (77.37 vs 77.78, CI
/// [-0.13, +0.97], slice 5b). Cloud meets more than twice as many failures (every operation is
/// refusable), each followed by a reroute or a wait, and both now count. Measured over 24 runs:
/// local 14.01 vs cloud 12.22, CI [-2.92, -0.68]. The fixture's level fell from ~77 to ~14
/// because it is contended: its plates wait mid-experiment far longer than they work. A
/// direction, not a magnitude.
#[test]
fn cloud_execution_efficiency_is_lower_because_it_meets_more_failures() {
    let arms = at_rate();

    let (lo, hi) = on("exec_eff", arms, exec_eff);
    assert!(hi < 0.0, "cloud's execution efficiency is no longer lower: [{lo}, {hi}]");
}

/// The first asymmetry, pinned in the direction it shifts, on the count it is a count of. The
/// core draws a local failure at a PROCESSING service only (S-61's rule, kept in rebuild slice
/// 5b), while a fleet device refuses any task it is handed: retrievals, parks, measurements and
/// returns too. So cloud meets more failures. Pinned on `failures` (every failure event) rather
/// than `rerouted` (experiments touched at least once), which saturates on this contended
/// fixture once a failure also moves the entries waiting behind it (23.33 vs 25.04 of 30, CI
/// [-0.06, +3.48]). Measured on failures: 9.46 vs 22.88, CI [11.60, 15.23]. A direction, not a
/// magnitude.
#[test]
fn cloud_records_more_failures_because_every_operation_is_refusable() {
    let arms = at_rate();

    let (lo, hi) = on("failures", arms, failures);
    assert!(lo > 0.0, "cloud's failures are not above local's: [{lo}, {hi}]");
}

/// The second asymmetry INVERTED at rebuild slice 5b. It was "only local pays for the downtime
/// it books": the old walk booked a cloud refusal's downtime on a calendar the device never
/// heard of, so a refusal cost cloud a hop and no wait. On the event core a refusal is answered
/// exactly as a drawn failure is: the host's server for that instrument is DOWN for `downtime`
/// and serves nothing until its repair, whichever transport reported it. So both pay, and cloud
/// pays more, because the refusals it meets beyond local's include pinned storage visits, which
/// wait the downtime out in place. Measured at 10x the fixture's window (downtime 600): 1807.1
/// vs 3580.0, CI [1397.5, 2148.3]; and cloud's own cycle time rises with the window, which is
/// the property: the downtime the host books is downtime the host's run honors.
#[test]
fn both_transports_pay_for_the_downtime_the_host_books() {
    let long = arms_over(RATE, RATE, Some(600.0));

    let (lo, hi) = on("avg_time at downtime 600", &long, avg_time);
    assert!(lo > 0.0, "cloud did not pay at least local's downtime: [{lo}, {hi}]");
    let cloud = (at_rate().1.clone(), long.1.clone());
    let (lo, hi) = on("cloud avg_time, downtime 60 -> 600", &(cloud.0, cloud.1), avg_time);
    assert!(lo > 0.0, "cloud's cycle time did not move with the downtime it books: [{lo}, {hi}]");
}

/// The other direction, and the reason the agreements above are evidence: hand the SAME
/// comparison a fleet failing 6x as often and it must reject. Reroutes are the metric
/// that cannot be explained away — more refusals means more of them rerouted — and if
/// this interval still bracketed 0 the harness would be measuring noise.
#[test]
fn a_real_shift_is_detected() {
    let (lo, hi) = on("rerouted at 6x", &arms(RATE, RATE * 6.0), rerouted);

    assert!(lo > 0.0, "a 6x failure rate went unnoticed: [{lo}, {hi}] still contains 0");
}
