//! Entries that stand for many experiments (`Protocol::count`): "this one, 800 times". The engine
//! draws when each copy arrives, on the same curve and over the same window as a generated week
//! (`arrivals::sample_times`), so an entry says WHAT and how many, and the parameters say when.
//!
//! The copies of every counted entry share one draw of arrivals, and which entry each arrival
//! belongs to is a shuffle of exactly `count` of each: the counts are kept to the unit, and no
//! entry gets the start of the week to itself. From its own stream, so a file with no count draws
//! nothing and a file with one shifts no other draw.

use super::Protocol;
use crate::demand::{self, DemandEvent, Entry};
use crate::parameters::Parameters;
use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

/// "CNTS". Owned by the counted entries' arrivals and no other stream.
const COUNT_SEED_SALT: u64 = 0x43_4E_54_53_00;

/// The most experiments one file may stand for: past it the figure is a slip of the hand, and a
/// run of it would exhaust memory before it said so. The parameters' own ceiling on arrivals.
const MOST: usize = crate::parameters::MOST_EXPERIMENTS;

/// When a deadline falls for an experiment arriving at `time`.
pub(super) fn due(p: &Protocol, time: f64) -> Option<f64> {
    p.due_in.map(|d| time + d).or(p.deadline)
}

/// What entry `index`'s results are reported under, if anything: a plain entry with no name (every
/// experiment of a saved week is one) stands for itself alone.
pub(super) fn entry(index: usize, p: &Protocol) -> Option<Entry> {
    let name = p.name.as_deref().map(str::trim).filter(|n| !n.is_empty());
    let called = || name.map_or_else(|| format!("Experiment {}", index + 1), str::to_string);
    (name.is_some() || p.count.is_some()).then(|| Entry { index, name: called().into() })
}

/// Refuse what a counted entry cannot mean.
pub(super) fn check(p: &Protocol) -> Result<(), String> {
    if p.due_in.is_some_and(|d| !(d > 0.0 && d.is_finite())) {
        return Err(format!("due_in {} must be a positive number of minutes", p.due_in.unwrap_or_default()));
    }
    if p.due_in.is_some() && p.deadline.is_some() {
        return Err("declares both deadline and due_in; give one".into());
    }
    match p.count {
        None => Ok(()),
        Some(0) => Err("count must be at least 1".into()),
        Some(_) if p.submit_time != 0.0 => Err("declares both count and submit_time; a counted entry's arrivals are drawn".into()),
        Some(_) if p.deadline.is_some() => Err("declares both count and deadline, a fixed minute; use due_in, minutes after each arrival".into()),
        Some(_) => Ok(()),
    }
}

/// How many experiments the file stands for, refused when it is more than a run can hold, or
/// when their plate-visits (plates x steps, repeats included) are (issue #62).
pub(super) fn total(experiments: &[Protocol]) -> Result<usize, String> {
    let n = experiments.iter().fold(0usize, |n, p| n.saturating_add(p.count.unwrap_or(1)));
    if n > MOST {
        return Err(format!("the file stands for {n} experiments; the most is {MOST}"));
    }
    let most = crate::parameters::MOST_VISITS;
    let visits = experiments.iter().fold(0usize, |v, p| v.saturating_add(visits(p)));
    if visits > most { Err(format!("the file asks for {visits} plate-visits; the most is {most}")) } else { Ok(n) }
}

/// One entry's plate-visits, every copy and repeat included; saturating, never wrapping.
fn visits(p: &Protocol) -> usize {
    let times = p.repeat.map_or(1, |r| r.times);
    [p.samples, p.steps.len(), times].iter().fold(p.count.unwrap_or(1), |v, &k| v.saturating_mul(k))
}

/// One entry as an event, with what only a counted entry still needs.
pub(super) struct Template {
    pub event: DemandEvent,
    pub count: Option<usize>,
    pub due_in: Option<f64>,
}

/// Every entry's experiments: a plain one as it stands, a counted one `count` times over.
pub(super) fn expand(templates: Vec<Template>, params: &Parameters, seed: u64) -> Vec<DemandEvent> {
    let mut rng = StdRng::seed_from_u64(seed ^ COUNT_SEED_SALT);
    let mut which: Vec<usize> = templates.iter().enumerate().flat_map(|(i, t)| std::iter::repeat_n(i, t.count.unwrap_or(0))).collect();
    which.shuffle(&mut rng);
    let times = crate::arrivals::sample_times(which.len(), params.duration(), &demand::curve(params), &mut rng);
    let copies: Vec<DemandEvent> = which.iter().zip(times).map(|(&i, time)| copy(&templates[i], time)).collect();
    templates.into_iter().filter(|t| t.count.is_none()).map(|t| t.event).chain(copies).collect()
}

fn copy(t: &Template, time: f64) -> DemandEvent {
    DemandEvent { time, deadline: t.due_in.map(|d| time + d), ..t.event.clone() }
}

#[cfg(test)]
mod tests {
    use crate::parameters::Parameters;
    use crate::protocol::from_json;

    const STEPS: &str = r#""steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]"#;

    fn file(entries: &[String]) -> String {
        format!("{{\"experiments\":[{}]}}", entries.join(","))
    }

    fn entry(fields: &str) -> String {
        format!("{{\"samples\":1,{fields}{STEPS}}}")
    }

    fn refused(fields: &str) -> String {
        from_json(&file(&[entry(fields)]), &Parameters::default(), 1).expect_err("refused")
    }

    /// 500 of one, 200 of another and one plain entry at minute 90: exactly that many of each, the
    /// plain one where it said, arrivals inside the run's duration (a week here), ids in arrival order.
    #[test]
    fn a_counted_entry_is_that_many_experiments_over_the_runs_duration() {
        let two = format!("{{\"samples\":2,\"count\":200,{}}}", STEPS);
        let text = file(&[entry("\"count\":500,"), two, entry("\"submit_time\":90.0,\"priority\":7,")]);
        let ev = from_json(&text, &Parameters::default(), 1).unwrap();
        let of = |n: usize| ev.iter().filter(|e| e.samples == n && e.priority.is_none()).count();
        assert_eq!((ev.len(), of(1), of(2)), (701, 500, 200));
        assert_eq!(ev.iter().find(|e| e.priority == Some(7)).unwrap().time, 90.0);
        assert!(ev.windows(2).all(|w| w[0].time <= w[1].time) && ev.iter().all(|e| (0.0..10080.0).contains(&e.time)));
        assert!(ev.iter().enumerate().all(|(i, e)| e.experiment_id == i));
    }

    /// The copies come at the hours the parameters say: at full daytime depth, peaking at 8, far
    /// more land in 4-12 than in 16-24; with no depth, about as many.
    #[test]
    fn the_copies_arrive_on_the_parameters_own_curve() {
        let share = |cyclicality: f64| {
            let p = Parameters { cyclicality, ..Parameters::default() };
            let ev = from_json(&file(&[entry("\"count\":4000,")]), &p, 3).unwrap();
            let within = |a: f64, b: f64| ev.iter().filter(|e| (a..b).contains(&(e.time.rem_euclid(1440.0) / 60.0))).count() as f64;
            within(4.0, 12.0) / within(16.0, 24.0)
        };
        assert!(share(1.0) > 5.0, "{}", share(1.0));
        assert!((share(0.0) - 1.0).abs() < 0.2, "{}", share(0.0));
    }

    /// Two entries of equal count are mixed through the week, not one after the other.
    #[test]
    fn the_entries_are_shuffled_together() {
        let two = format!("{{\"samples\":2,\"count\":400,{}}}", STEPS);
        let ev = from_json(&file(&[entry("\"count\":400,"), two]), &Parameters::default(), 5).unwrap();
        let first_half = ev[..400].iter().filter(|e| e.samples == 1).count();
        assert!((150..250).contains(&first_half), "{first_half} of the first entry in the first half");
    }

    /// Same seed, same week; another seed, another; and a file with no count reads no draw at all.
    #[test]
    fn the_seed_draws_the_counted_arrivals_and_nothing_else() {
        let times = |text: &str, seed| from_json(text, &Parameters::default(), seed).unwrap().iter().map(|e| e.time).collect::<Vec<_>>();
        let counted = file(&[entry("\"count\":50,")]);
        assert_eq!(times(&counted, 1), times(&counted, 1));
        assert_ne!(times(&counted, 1), times(&counted, 2));
        let plain = file(&[entry("\"submit_time\":5.0,"), entry("\"submit_time\":9.0,")]);
        assert_eq!(times(&plain, 1), times(&plain, 2));
    }

    /// `due_in` is minutes after EACH arrival, on a counted entry and on a plain one, and it is
    /// the deadline edf needs.
    #[test]
    fn due_in_counts_from_each_arrival() {
        let p = Parameters { scheduler_type: "edf".into(), ..Parameters::default() };
        let text = file(&[entry("\"count\":30,\"due_in\":480.0,"), entry("\"submit_time\":100.0,\"due_in\":60.0,")]);
        let ev = from_json(&text, &p, 1).unwrap();
        assert!(ev.iter().all(|e| e.deadline == Some(e.time + if e.time == 100.0 { 60.0 } else { 480.0 })));
    }

    #[test]
    fn what_a_count_cannot_mean_is_refused_by_name() {
        assert!(refused("\"count\":0,").contains("count must be at least 1"));
        assert!(refused("\"count\":5,\"submit_time\":3.0,").contains("both count and submit_time"));
        assert!(refused("\"count\":5,\"deadline\":300.0,").contains("use due_in"));
        assert!(refused("\"deadline\":300.0,\"due_in\":60.0,").contains("both deadline and due_in"));
        assert!(refused("\"due_in\":0.0,").contains("due_in 0 must be a positive"));
        assert!(refused("\"count\":2000000,").contains("the most is 1000000"));
    }

    /// Names are labels: the week with them is the week without.
    #[test]
    fn names_change_nothing() {
        let named = r#"{"experiments":[{"name":"Viability","samples":1,"count":9,"steps":[{"name":"Dispense","type":"Liquid handler","kind":"Multi/Short","samples":[0],"deps":[]}]}]}"#;
        let plain = file(&[entry("\"count\":9,")]);
        let week = |t: &str| from_json(t, &Parameters::default(), 1).unwrap().iter().map(|e| (e.time, e.samples, e.steps)).collect::<Vec<_>>();
        assert_eq!(week(named), week(&plain));
    }
}
