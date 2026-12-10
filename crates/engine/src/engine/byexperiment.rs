//! How each entry of an experiment file fared: "Viability assay, 400 of them", one row per name. Times are TIME TO
//! RESULT, submission to finish, the wait for storage room included, which is what a person
//! waiting for one experiment sees and what a deadline is measured against. (`Results.avg_time`
//! starts at admission, so the entries' mean time to result is it plus `avg_backlog_time`.)
//! An event with no entry (a generated week, or a file's plain unnamed entry) has no row.

use super::types::{Deadlines, Outcome};
use crate::demand::DemandEvent;
use std::collections::{BTreeMap, HashMap};

/// One entry's experiments. `p90_result_time` is the time within which 90% of them finished.
/// `avg_wait_time` is the minutes of the average time to result spent waiting: for storage room,
/// then a plate's for instruments.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct EntryResult {
    /// The entry's position in the file, from 0.
    pub entry: usize,
    pub name: String,
    pub experiments: usize,
    pub avg_result_time: f64,
    pub p90_result_time: f64,
    pub avg_wait_time: f64,
    pub deadlines: Deadlines,
}

/// Time to result over some experiments: its mean, the time 90% finished within, and the minutes of
/// the mean spent waiting (for storage room, then a plate's for instruments). Zeros over none.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ResultTimes {
    pub avg: f64,
    pub p90: f64,
    pub wait: f64,
}

impl ResultTimes {
    pub fn of<'a>(outcomes: impl IntoIterator<Item = &'a Outcome>) -> Self {
        let (mut times, mut wait) = (Vec::new(), 0.0);
        for o in outcomes {
            times.push(o.time_to_result());
            wait += o.backlog_time + o.idle_per_plate();
        }
        if times.is_empty() {
            return Self::default();
        }
        times.sort_by(f64::total_cmp);
        let n = times.len() as f64;
        Self { avg: times.iter().sum::<f64>() / n, p90: percentile(&times, 0.9), wait: wait / n }
    }
}

/// One row per NAME, in the file order of the name's first entry: entries that share a name are
/// one row (issue #31: 1 800 entries under three names are three rows), and `entry` is the first.
pub(super) fn of(events: &[DemandEvent], outcomes: &[Outcome]) -> Vec<EntryResult> {
    let by_id: HashMap<usize, &DemandEvent> = events.iter().filter(|e| e.entry.is_some()).map(|e| (e.experiment_id, e)).collect();
    let mut first: HashMap<&str, usize> = HashMap::new();
    for e in events.iter().filter_map(|e| e.entry.as_ref()) {
        let at = first.entry(&e.name).or_insert(e.index);
        *at = (*at).min(e.index);
    }
    let mut entries: BTreeMap<usize, Vec<(&DemandEvent, &Outcome)>> = BTreeMap::new();
    for o in outcomes {
        if let Some(e) = by_id.get(&o.path.experiment_id) {
            let name = &e.entry.as_ref().expect("filtered above").name;
            entries.entry(first[&**name]).or_default().push((e, o));
        }
    }
    entries.into_iter().map(|(entry, runs)| row(entry, &runs)).collect()
}

fn row(entry: usize, runs: &[(&DemandEvent, &Outcome)]) -> EntryResult {
    let times = ResultTimes::of(runs.iter().map(|(_, o)| *o));
    let late = runs.iter().filter_map(|(e, o)| e.deadline.map(|d| o.finish - d));
    EntryResult {
        entry,
        name: runs[0].0.entry.as_ref().map_or(String::new(), |e| e.name.to_string()),
        experiments: runs.len(),
        avg_result_time: times.avg,
        p90_result_time: times.p90,
        avg_wait_time: times.wait,
        deadlines: late.fold(Deadlines::default(), Deadlines::count),
    }
}

/// The least of `sorted` that at least a `p` share of them do not exceed (nearest rank).
fn percentile(sorted: &[f64], p: f64) -> f64 {
    let rank = (p * sorted.len() as f64 - 1e-9).ceil().max(1.0) as usize;
    sorted[rank.min(sorted.len()) - 1]
}

#[cfg(test)]
mod tests {
    use super::percentile;

    /// Of ten, nine are within the ninth; of one, the only one; of eleven, 90% is 9.9, so ten.
    #[test]
    fn the_90th_percentile_is_a_time_ninety_percent_finished_within() {
        let first = |n: usize| (1..=n).map(|i| i as f64).collect::<Vec<_>>();
        assert_eq!([1, 10, 11, 20].map(|n| percentile(&first(n), 0.9)), [1.0, 9.0, 10.0, 18.0]);
    }
}
