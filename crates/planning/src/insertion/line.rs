//! One instrument's remaining sequence PROJECTED with planned minutes, and what inserting an entry
//! into it costs (the module header's steps 2 and 3).
//!
//! Entry k starts at `max(alpha_k, end of entry k-1)`, the first no earlier than the instrument is
//! free. An entry inserted before entry k starts at `max(alpha_x, end of entry k-1)` and ends at
//! `C_x`; the push it gives the entries after it, `d`, is absorbed by the idle gaps `g` before
//! them: `d_k = max(0, C_x - start_k)`, then `d_j = max(0, d_{j-1} - g_j)`.

/// The remaining (not yet started) entries of one instrument's sequence, projected.
#[derive(Debug, Clone, Default)]
pub(super) struct Line {
    /// Each entry's place in the instrument's whole sequence, and that sequence's length.
    pub at: Vec<usize>,
    pub len: usize,
    /// Each entry's weight (its experiment's), when it can start (its planned start), its minutes.
    pub weight: Vec<f64>,
    pub alpha: Vec<f64>,
    pub minutes: Vec<f64>,
    /// Each entry's projected start ([`Line::project`]).
    pub start: Vec<f64>,
    /// When the instrument can start its first remaining entry (its repair, the work in service).
    pub free: f64,
}

/// An entry to insert: when it can be at the instrument, its minutes there, its weight.
#[derive(Debug, Clone, Copy)]
pub(super) struct Entry {
    pub alpha: f64,
    pub minutes: f64,
    pub weight: f64,
}

/// What inserting an entry at one place gives: its projected start, and the cost
/// `w_x C_x + sum of w_y d_y`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Cost {
    pub start: f64,
    pub cost: f64,
}

impl Line {
    /// Each entry's projected start.
    pub fn project(&mut self) {
        let mut end = self.free;
        let mut start = |(&a, &p): (&f64, &f64)| {
            let s = a.max(end);
            end = s + p;
            s
        };
        self.start = self.alpha.iter().zip(&self.minutes).map(&mut start).collect();
    }

    /// How many entries remain.
    pub fn count(&self) -> usize {
        self.at.len()
    }

    /// The place in the whole sequence of an entry inserted before remaining entry `k` (at the
    /// end for `k` = [`Line::count`]).
    pub fn place(&self, k: usize) -> usize {
        self.at.get(k).copied().unwrap_or(self.len)
    }

    /// The projected end of the entry before remaining entry `k` (`free` for the first).
    fn before(&self, k: usize) -> f64 {
        if k == 0 { self.free } else { self.start[k - 1] + self.minutes[k - 1] }
    }

    /// Inserting `x` before remaining entry `k`: its start, and the cost.
    pub fn cost(&self, k: usize, x: &Entry) -> Cost {
        let start = x.alpha.max(self.before(k));
        let done = start + x.minutes;
        let (mut push, mut cost) = (done - self.before(k), x.weight * done);
        for j in k..self.count() {
            push = (push - (self.start[j] - self.before(j))).max(0.0);
            if push <= 0.0 {
                break;
            }
            cost += self.weight[j] * push;
        }
        Cost { start, cost }
    }
}
