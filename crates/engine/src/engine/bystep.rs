//! How each NAMED step fared across the run (issue #31): "image: 9 000 visits, 8 820 done, 180
//! expired, waited 4.2 min on average, 12 finished after their due time". A step is named in an
//! experiment file (`Step::name`); one name may stand for many steps of many experiments (a
//! repeated step keeps its name in every copy). An unnamed step has no row.
//!
//! Every figure is per PLATE-visit and measured from the step's ANCHOR (its scheduled release,
//! else the instant it was released, `paths::window`). Nothing here judges: a late figure exists
//! only where the file states the window (`max_wait` for a start, `due` for a finish).

use std::collections::HashMap;

/// One step name's row.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct StepResult {
    pub name: String,
    /// Plate-visits released.
    pub visits: usize,
    /// Plate-visits served to completion.
    pub done: usize,
    /// Plate-visits skipped at their `expires` (issue #23).
    pub expired: usize,
    /// Mean minutes from the anchor to the start, over the visits that started.
    pub avg_wait: f64,
    /// Visits that started later than the step's `max_wait` after it became ready.
    pub late_starts: usize,
    /// Visits that finished later than the step's `due` after its anchor.
    pub late_finishes: usize,
    /// The worst finish after its due time, in minutes (0 when none was late).
    pub worst_lateness: f64,
    /// Visits performed inside every window the step states: started within `max_wait` and
    /// finished by `due` (issue #32: what a person's "95% on time" counts).
    pub on_time: usize,
}

/// A watched visit: its anchor, when it became ready, its `max_wait` and `due`.
#[derive(Debug, Clone, Copy)]
pub struct Opened {
    pub anchor: f64,
    pub ready: f64,
    pub max_wait: Option<f64>,
    pub due: Option<f64>,
}

/// One row as it accrues: where its name came first, the row, and the waits of its starts.
#[derive(Clone, Debug, Default)]
struct Acc {
    order: usize,
    row: StepResult,
    wait: f64,
    started: usize,
}

/// The run's rows as they accrue, by name, and the open visits by key.
#[derive(Clone, Debug)]
pub struct StepBook<K> {
    rows: HashMap<String, Acc>,
    open: HashMap<K, (String, Opened, bool)>,
}

impl<K> Default for StepBook<K> {
    fn default() -> Self {
        Self { rows: HashMap::new(), open: HashMap::new() }
    }
}

impl<K: std::hash::Hash + Eq> StepBook<K> {
    /// A visit of `plates` plates of step `name` is released, keyed `key`.
    pub fn released(&mut self, key: K, name: &str, plates: usize, opened: Opened) {
        let order = self.rows.len();
        let acc = self.rows.entry(name.to_string()).or_insert_with(|| Acc { order, row: StepResult { name: name.into(), ..Default::default() }, ..Default::default() });
        acc.row.visits += plates;
        self.open.insert(key, (name.to_string(), opened, false));
    }

    /// The visit keyed `key` started at `t`.
    pub fn started(&mut self, key: &K, plates: usize, t: f64) {
        let Some((name, o, late)) = self.open.get_mut(key) else { return };
        let acc = self.rows.get_mut(name.as_str()).expect("opened under its name");
        (acc.wait, acc.started) = (acc.wait + (t - o.anchor) * plates as f64, acc.started + plates);
        *late = o.max_wait.is_some_and(|w| t - o.ready > w + 1e-9);
        acc.row.late_starts += plates * usize::from(*late);
    }

    /// The visit keyed `key` finished at `t`.
    pub fn finished(&mut self, key: &K, plates: usize, t: f64) {
        let Some((name, o, late_start)) = self.open.remove(key) else { return };
        let row = &mut self.rows.get_mut(&name).expect("opened under its name").row;
        row.done += plates;
        let late = o.due.map_or(0.0, |d| t - (o.anchor + d));
        if late > 1e-9 {
            row.late_finishes += plates;
            row.worst_lateness = row.worst_lateness.max(late);
        }
        row.on_time += plates * usize::from(late <= 1e-9 && !late_start);
    }

    /// The visit keyed `key` was skipped (expired) or given up on: it never finishes.
    pub fn dropped(&mut self, key: &K, plates: usize, expired: bool) {
        let Some((name, _, _)) = self.open.remove(key) else { return };
        self.rows.get_mut(&name).expect("opened under its name").row.expired += plates * usize::from(expired);
    }

    /// Every row, in the order its name was first released.
    pub fn rows(self) -> Vec<StepResult> {
        let mut rows: Vec<Acc> = self.rows.into_values().collect();
        rows.sort_by_key(|a| a.order);
        rows.into_iter().map(|a| StepResult { avg_wait: if a.started == 0 { 0.0 } else { a.wait / a.started as f64 }, ..a.row }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two visits of "feed", due 60 after an anchor at 0: one starts at 10 and ends at 40, the
    /// other starts at 30 and ends at 90 (30 late); a third is skipped.
    #[test]
    fn a_row_counts_its_visits_waits_and_lateness() {
        let mut book = StepBook::default();
        let opened = Opened { anchor: 0.0, ready: 0.0, max_wait: Some(20.0), due: Some(60.0) };
        (0..3).for_each(|k| book.released(k, "feed", 1, opened));
        book.started(&0, 1, 10.0);
        book.finished(&0, 1, 40.0);
        book.started(&1, 1, 30.0);
        book.finished(&1, 1, 90.0);
        book.dropped(&2, 1, true);
        let r = &book.rows()[0];
        assert_eq!((r.visits, r.done, r.expired, r.late_starts, r.late_finishes), (3, 2, 1, 1, 1));
        assert_eq!((r.avg_wait, r.worst_lateness, r.on_time), (20.0, 30.0, 1));
    }
}
