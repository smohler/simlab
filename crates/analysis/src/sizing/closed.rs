//! How long an experiment waited for people: the minutes of its time to result, from submission to
//! finish, when the lab was closed and none of its plates was at work. Outside the lab's hours no
//! new experiment starts (`engine/core/dispatch.rs`), so one submitted at night waits for the
//! opening however many instruments stand idle; one under way runs on and waits for nobody. This is
//! the part of a lab's time to result that buying instruments cannot shorten, measured.

use crate::engine::{Outcome, Results};
use crate::parameters::Hours;

type Span = (f64, f64);

/// The mean of it over every experiment that finished; 0 round the clock.
pub(super) fn closed_wait(r: &Results) -> f64 {
    if r.hours.always_open() {
        return 0.0;
    }
    let done: Vec<&Outcome> = r.experiments.iter().filter(|o| o.finish.is_finite() && o.finish >= o.requested).collect();
    if done.is_empty() {
        return 0.0;
    }
    done.iter().map(|o| waited_closed(o, &r.hours)).sum::<f64>() / done.len() as f64
}

/// `o`'s minutes idle (no plate at work) while the lab was closed.
fn waited_closed(o: &Outcome, hours: &Hours) -> f64 {
    idle(o.requested, o.finish, working(o)).iter().map(|&(a, b)| (b - a) - hours.open_minutes(a, b)).sum()
}

/// When any of `o`'s plates was at an instrument, merged and in order.
fn working(o: &Outcome) -> Vec<Span> {
    let mut spans: Vec<Span> = o.path.dots.iter().flat_map(|d| d.steps.iter().enumerate().map(move |(i, _)| (d.arrivals[i] + d.idles[i], d.departures[i]))).collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    spans
}

/// The gaps of `[from, to]` that `work` (sorted) leaves.
fn idle(from: f64, to: f64, work: Vec<Span>) -> Vec<Span> {
    let (mut out, mut at) = (Vec::new(), from);
    for (s, e) in work {
        if s > at {
            out.push((at, s.min(to)));
        }
        at = at.max(e);
    }
    if to > at {
        out.push((at, to));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::idle;

    #[test]
    fn the_gaps_are_what_the_work_leaves_of_the_span() {
        assert_eq!(idle(0.0, 100.0, vec![(10.0, 20.0), (15.0, 30.0), (50.0, 60.0)]), [(0.0, 10.0), (30.0, 50.0), (60.0, 100.0)]);
        assert_eq!(idle(0.0, 10.0, vec![(0.0, 10.0)]), []);
    }
}
