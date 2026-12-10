use super::{Clock, Virtual};
use std::time::{Duration, Instant};

/// `Virtual` is the loop's old `let mut clock = 0.0`: it starts at zero, costs no wall
/// time, and is usable behind `&mut dyn Clock` (S-19 selects the clock at one site).
/// `advance_to` ASSIGNS — a reordering scheduler returns an `entry_time` behind the
/// current instant, and clamping to the max would change what `enqueue_arrived` admits.
#[test]
fn a_virtual_clock_assigns_without_clamping_and_never_sleeps() {
    let mut v = Virtual::default();
    assert_eq!(v.now(), 0.0);
    let c: &mut dyn Clock = &mut v;
    let t0 = Instant::now();
    c.advance_to(10_080.0);
    assert!(t0.elapsed().as_millis() < 50, "a simulated week must cost no wall time");
    c.advance_to(120.0);
    assert_eq!(c.now(), 120.0, "must not ratchet — see Clock::advance_to");
}

/// S-18: `Real` at `time_factor <= 0` must READ what `Virtual` reads (a wall-derived
/// `now()` divided by zero is the alternative) and must not sleep.
#[test]
fn real_at_a_non_positive_time_factor_degenerates_to_virtual() {
    for factor in [0.0, -5.0] {
        let (mut real, mut virt) = (super::Real::new(factor), Virtual::default());
        let t0 = Instant::now();
        for t in [0.0, 37.5, 10_080.0, 120.0] {
            real.advance_to(t);
            virt.advance_to(t);
            assert_eq!(real.now(), virt.now(), "factor {factor}, t = {t}");
        }
        assert!(t0.elapsed().as_millis() < 50, "a whole week must cost no wall time at {factor}");
    }
}

/// A positive factor makes wall time pass, and the reading comes BACK as simulated minutes.
#[test]
fn real_sleeps_and_reports_back_in_simulated_minutes() {
    let mut real = super::Real::new(20.0); // 20 real ms per simulated minute
    let t0 = Instant::now();
    real.advance_to(5.0);
    let waited = t0.elapsed().as_secs_f64() * 1000.0;
    assert!(waited >= 100.0, "5 min x 20 ms must sleep >= 100 ms, slept {waited}");
    assert!(real.now() >= 5.0 && real.now() < 60.0, "simulated minutes, not real ms: {}", real.now());
}

/// S-99: real time spent OUTSIDE `advance_to` is not simulated time — the reading used to
/// be `start.elapsed() / time_factor`, so a 40 ms sleep read as 40 simulated minutes — and
/// the origin is not a free advance either (a fleet's bring-up before the first tick).
#[test]
fn wall_time_outside_advance_to_does_not_move_the_reading() {
    let mut real = super::Real::new(1.0);
    std::thread::sleep(Duration::from_millis(40));
    assert_eq!(real.now(), 0.0, "the clock's origin advanced admission");
    real.advance_to(3.0);
    std::thread::sleep(Duration::from_millis(40));
    assert_eq!(real.now(), 3.0, "40 real ms became simulated minutes");
}

/// S-114: no budget is never exhausted (zero is unbounded — taking it literally admitted
/// nothing on eight cloud runs), and a budget is spent once that many real seconds pass,
/// measured from the clock's own start.
#[test]
fn a_budget_is_spent_once_that_many_real_seconds_have_passed() {
    assert!(!Virtual::default().exhausted(), "a virtual clock has no wall");
    assert!(!super::Real::new(1.0).within(0).exhausted(), "zero seconds is no budget");
    let short = super::Real::new(1.0).within(1);
    assert!(!short.exhausted(), "a second has not passed yet");
    std::thread::sleep(Duration::from_millis(1010));
    assert!(short.exhausted(), "a second has passed");
    assert!(!super::Real::new(1.0).exhausted(), "and an unbudgeted Real never is");
}
