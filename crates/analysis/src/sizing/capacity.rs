//! "How much can my lab carry?" (issue #44): the most work the lab on hand carries with every
//! window the PERSON stated met as often as they asked (`Stop::OnTime`, `until.rs`). The week's
//! counts are scaled (`load::point`): doubled from the week's own while the windows hold, halved
//! while they do not, then halved between the two until a count apart. It assumes more work never
//! makes the windows easier to meet; each count measured is a row, and none is graded.

use super::load::{point, Point};
use super::{Stop, Week};

/// Furthest from the week's own counts the search goes, either way.
const RANGE: f64 = 64.0;
/// Bisection steps at most (64x to a count apart takes about 12).
const STEPS: usize = 16;

/// What the search found: every count it measured, in the order measured, and the greatest that
/// met the windows (`None` if not even 1/64 of the week did); `capped` when 64x still met them,
/// or when a larger count than the last met is past what a run can hold (`stopped` says which and
/// why, issue #62: the search ends there instead of failing).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Found {
    pub points: Vec<Point>,
    pub most: Option<Point>,
    pub capped: bool,
    pub stopped: Option<String>,
}

/// The search. `stop` must be `on-time`: with no windows stated there is no "carries" to find.
pub fn search(week: &Week, stop: Stop) -> Result<Found, String> {
    let Stop::OnTime(_) = stop else { return Err("--load --until needs on-time: the windows the work states".into()) };
    let mut probe = Probe { week, stop, found: Found { points: Vec::new(), most: None, capped: false, stopped: None } };
    let (lo, hi) = probe.bracket()?;
    probe.found.capped = hi.is_none();
    if let (Some(lo), Some(hi)) = (lo, hi) {
        probe.bisect(lo, hi)?;
    }
    Ok(probe.found)
}

/// The week, the stop, and what has been measured so far.
struct Probe<'a> {
    week: &'a Week<'a>,
    stop: Stop,
    found: Found,
}

impl Probe<'_> {
    /// The lab at `multiple` of the week's counts: are the windows met?
    fn met(&mut self, multiple: f64) -> Result<bool, String> {
        let p = point(self.week, multiple)?;
        let met = self.stop.met(&p.figures)?;
        if met && self.found.most.as_ref().is_none_or(|b| b.multiple < multiple) {
            self.found.most = Some(p.clone());
        }
        self.found.points.push(p);
        Ok(met)
    }

    /// The greatest multiple met and the least not met, by doubling or halving from 1.
    fn bracket(&mut self) -> Result<(Option<f64>, Option<f64>), String> {
        let up = self.met(1.0)?;
        let (mut m, step) = if up { (2.0, 2.0) } else { (0.5, 0.5) };
        let (mut lo, mut hi) = if up { (Some(1.0), None) } else { (None, Some(1.0)) };
        while (1.0 / RANGE..=RANGE).contains(&m) && (lo.is_none() || hi.is_none()) {
            let Some(met) = self.within(m)? else { break };
            if met { lo = Some(m) } else { hi = Some(m) }
            m *= step;
        }
        Ok((lo, hi))
    }

    /// [`Probe::met`], or `None` when `multiple` is larger than the week's own (which ran) and a
    /// run refuses it: only the counts changed, so it is past a ceiling, and the search stops.
    fn within(&mut self, multiple: f64) -> Result<Option<bool>, String> {
        match self.met(multiple) {
            Err(why) if multiple > 1.0 => {
                self.found.stopped = Some(super::load::past(multiple, &why));
                Ok(None)
            }
            met => met.map(Some),
        }
    }

    /// Halve between `lo` (met) and `hi` (not) until their counts are one experiment apart.
    fn bisect(&mut self, mut lo: f64, mut hi: f64) -> Result<(), String> {
        for _ in 0..STEPS {
            if self.count(hi).saturating_sub(self.count(lo)) <= 1 {
                break;
            }
            let mid = (lo + hi) / 2.0;
            if self.met(mid)? { lo = mid } else { hi = mid }
        }
        Ok(())
    }

    fn count(&self, multiple: f64) -> usize {
        self.found.points.iter().find(|p| p.multiple == multiple).map_or(0, |p| p.figures.experiments)
    }
}
