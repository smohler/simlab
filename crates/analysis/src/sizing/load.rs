//! "How much can my lab do?": the lab on hand, with the week's counts scaled down and up, and its
//! entries at fixed minutes repeated or thinned at those minutes (`timed.rs`). No count is called
//! its maximum; the figures say how each one went.

use super::{Busy, Figures, Week};
use crate::protocol;

/// The counts measured, as multiples of the week's own.
pub const MULTIPLES: [f64; 10] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 2.5, 3.0, 4.0];

/// The lab at one count: its figures, its busiest instrument type, and every type it was short of
/// (all of that type occupied while a plate waited for one, `busiest.rs`), busiest first.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Point {
    pub multiple: f64,
    pub figures: Figures,
    pub busiest: Option<Busy>,
    pub short: Vec<Busy>,
}

/// The week's counts times `multiple`, on the lab on hand.
pub fn point(week: &Week, multiple: f64) -> Result<Point, String> {
    match week.experiments {
        Some(text) => of(&Week { experiments: Some(&scaled(text, multiple)?), ..week.clone() }, multiple),
        None => {
            let total_experiments = times(week.params.total_experiments, multiple);
            of(&Week { params: &crate::parameters::Parameters { total_experiments, ..week.params.clone() }, ..week.clone() }, multiple)
        }
    }
}

/// Every count in [`MULTIPLES`], up to the first larger than the week's own that a run refuses,
/// and why it stopped there (`stopped`). Only the counts change between rows and the week's own
/// ran, so such a refusal is a ceiling (issue #62), and the rows below it still stand.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Loads {
    pub points: Vec<Point>,
    pub stopped: Option<String>,
}

/// The lab at each count in [`MULTIPLES`], stopping at a ceiling rather than failing on it.
pub fn points(week: &Week) -> Result<Loads, String> {
    let mut loads = Loads { points: Vec::new(), stopped: None };
    for &m in &MULTIPLES {
        match point(week, m) {
            Ok(p) => loads.points.push(p),
            Err(why) if m > 1.0 => return Ok(Loads { stopped: Some(past(m, &why)), ..loads }),
            Err(why) => return Err(why),
        }
    }
    Ok(loads)
}

/// Why a scaled-up count was not measured.
pub(super) fn past(multiple: f64, why: &str) -> String {
    format!("stopped at {multiple} times the week, which a run refuses: {why}")
}

fn of(week: &Week, multiple: f64) -> Result<Point, String> {
    let (graph, r) = week.run(week.lab)?;
    let types = super::busiest::of(&graph, &r);
    Ok(Point { multiple, figures: Figures::of(&r), busiest: types.busiest, short: types.short })
}

fn times(n: usize, multiple: f64) -> usize {
    ((n as f64 * multiple).round() as usize).max(1)
}

/// The file with every entry scaled: a counted entry's count times `multiple`, and an entry with
/// no count, which arrives at a minute of its own, repeated at that minute (`timed.rs`). The copies
/// of an entry stand together, in the file's order.
pub(super) fn scaled(text: &str, multiple: f64) -> Result<String, String> {
    let mut file = protocol::parse(text)?;
    let minutes: Vec<f64> = file.experiments.iter().filter(|p| p.count.is_none()).map(|p| p.submit_time).collect();
    let mut copies = super::timed::copies(&minutes, multiple).into_iter();
    let each = |mut p: protocol::Protocol| {
        let n = p.count.map_or_else(|| copies.next().unwrap_or(0), |_| 1);
        p.count = p.count.map(|c| times(c, multiple));
        std::iter::repeat_n(p, n)
    };
    file.experiments = std::mem::take(&mut file.experiments).into_iter().flat_map(each).collect();
    serde_json::to_string(&file).map_err(|e| e.to_string())
}

/// The window the arrivals were drawn over (the run's duration, `Parameters::duration`), as every
/// layer names it: "a week" only when it is one, else "in 14.0 days".
pub fn window(week: &Week) -> String {
    let minutes = week.params.duration();
    if minutes == crate::parameters::SIM_DURATION_MINUTES { "a week".to_string() } else { format!("in {:.1} days", minutes / 1440.0) }
}

/// How the file's entries at a fixed `submit_time` were scaled, in a sentence; none when it has none.
pub fn timed_note(week: &Week) -> Option<String> {
    let n = timed(week);
    let (entries, them) = if n == 1 { ("entry", "it") } else { ("entries", "them") };
    (n > 0).then(|| format!("{n} {entries} at a fixed submit_time were scaled by repeating {them} at their own minutes: at m times, each appears floor(m) times, and the fraction keeps an evenly spaced subset."))
}

/// How many of the file's entries arrive at a fixed minute, scaled by repetition (`timed.rs`);
/// none for a generated week or a file that does not parse (whose run says why).
pub fn timed(week: &Week) -> usize {
    let file = week.experiments.and_then(|t| protocol::parse(t).ok());
    file.map_or(0, |f| f.experiments.iter().filter(|p| p.count.is_none()).count())
}
