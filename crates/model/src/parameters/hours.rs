//! When the lab is staffed. Outside its hours nobody starts a new experiment; one already under way
//! runs on through its later steps on the lab's automation (`engine/core/dispatch.rs`). Every day
//! is alike.

use super::Parameters;

const DAY: f64 = 1440.0;
/// Far above the rounding of a week's minutes, far below any step: an opening instant computed as
/// `day + open` must read as open.
const EPS: f64 = 1e-6;

/// The staffed window, in minutes of the day. `close` before `open` runs past midnight.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Hours {
    open: f64,
    close: f64,
}

impl Default for Hours {
    fn default() -> Self {
        Self::of(0.0, 24.0)
    }
}

impl Hours {
    /// From hours of the day. Equal hours, or 0 to 24, are round the clock.
    pub fn of(open_hour: f64, close_hour: f64) -> Self {
        Self { open: open_hour * 60.0, close: close_hour * 60.0 }
    }

    pub fn always_open(&self) -> bool {
        self.open == self.close || (self.open <= 0.0 && self.close >= DAY)
    }

    /// "08:00 to 18:00", or "round the clock".
    pub fn text(&self) -> String {
        if self.always_open() {
            return "round the clock".into();
        }
        let clock = |m: f64| format!("{:02}:{:02}", (m / 60.0) as u32, (m % 60.0) as u32);
        format!("{} to {}", clock(self.open), clock(self.close))
    }

    pub fn is_open(&self, t: f64) -> bool {
        if self.always_open() {
            return true;
        }
        let m = (t + EPS).rem_euclid(DAY);
        if self.open < self.close { self.open <= m && m < self.close } else { m >= self.open || m < self.close }
    }

    /// Minutes in one open spell: a day round the clock.
    pub fn span(&self) -> f64 {
        if self.always_open() { DAY } else { (self.close - self.open).rem_euclid(DAY) }
    }

    /// When the open spell holding `t` closes: infinite round the clock. `t` must be open.
    pub fn close_after(&self, t: f64) -> f64 {
        if self.always_open() {
            return f64::INFINITY;
        }
        let day = ((t + EPS) / DAY).floor() * DAY;
        let m = (t + EPS).rem_euclid(DAY);
        if self.open < self.close || m < self.close { day + self.close } else { day + DAY + self.close }
    }

    /// Minutes of `[from, to]` the lab is open. A spell that runs past midnight is counted from the
    /// day it opens, so each day before `from` that could reach into it is looked at too.
    pub fn open_minutes(&self, from: f64, to: f64) -> f64 {
        if to <= from || self.always_open() {
            return (to - from).max(0.0);
        }
        let first = (from / DAY).floor() as i64 - 1;
        let last = (to / DAY).floor() as i64;
        (first..=last).map(|d| d as f64 * DAY + self.open).map(|o| (to.min(o + self.span()) - from.max(o)).max(0.0)).sum()
    }

    /// `t`, or the next opening when the lab is closed at `t`.
    pub fn next_open(&self, t: f64) -> f64 {
        if self.is_open(t) {
            return t;
        }
        let today = (t / DAY).floor() * DAY + self.open;
        if today > t { today } else { today + DAY }
    }
}

impl Parameters {
    pub fn hours(&self) -> Hours {
        Hours::of(self.open_hour, self.close_hour)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_the_clock_changes_no_time() {
        for hours in [Hours::default(), Hours::of(9.0, 9.0), Hours::of(0.0, 24.0)] {
            assert!(hours.always_open());
            for t in [0.0, 0.1, 719.999, 1440.0, 98_765.432_1] {
                assert_eq!(hours.next_open(t), t);
            }
        }
    }

    /// 8 to 18: open at 480, closed at 1080, and the next opening is 480 of the next day.
    #[test]
    fn a_day_window_opens_and_closes_on_its_hours() {
        let h = Hours::of(8.0, 18.0);
        let open: Vec<bool> = [479.0, 480.0, 1079.0, 1080.0, 1440.0 + 480.0].iter().map(|&t| h.is_open(t)).collect();
        assert_eq!(open, [false, true, true, false, true]);
        assert_eq!((h.next_open(0.0), h.next_open(600.0), h.next_open(1080.0)), (480.0, 600.0, 1920.0));
    }

    /// A spell closes at its own close: 18:00 for 8 to 18; the next morning for 22 to 6.
    #[test]
    fn a_spell_closes_at_its_close() {
        assert_eq!(Hours::of(8.0, 18.0).close_after(600.0), 1080.0);
        let night = Hours::of(22.0, 6.0);
        assert_eq!((night.close_after(1330.0), night.close_after(1440.0 + 100.0)), (1440.0 + 360.0, 1440.0 + 360.0));
        assert!(Hours::default().close_after(5.0).is_infinite());
    }

    /// Open minutes of a span, worked by hand: 8 to 18 is open 600 of each day's 1440; 22 to 6
    /// is open from 22:00 into the next morning.
    #[test]
    fn a_span_counts_only_its_open_minutes() {
        let day = Hours::of(8.0, 18.0);
        assert_eq!((day.open_minutes(0.0, 1440.0), day.open_minutes(1000.0, 2000.0), day.open_minutes(1080.0, 1920.0)), (600.0, 80.0 + 80.0, 0.0));
        assert_eq!(day.open_minutes(0.0, 3.0 * 1440.0), 1800.0);
        let night = Hours::of(22.0, 6.0);
        assert_eq!((night.open_minutes(0.0, 1440.0), night.open_minutes(1300.0, 1800.0)), (360.0 + 120.0, 120.0 + 360.0));
        assert_eq!((Hours::default().open_minutes(5.0, 65.0), day.open_minutes(9.0, 2.0)), (60.0, 0.0));
    }

    /// 22 to 6 runs past midnight.
    #[test]
    fn a_night_window_runs_past_midnight() {
        let h = Hours::of(22.0, 6.0);
        let open: Vec<bool> = [0.0, 359.0, 360.0, 1319.0, 1320.0].iter().map(|&t| h.is_open(t)).collect();
        assert_eq!(open, [true, true, false, false, true]);
        assert_eq!(h.next_open(360.0), 1320.0);
    }

    /// An opening always reads as open and is never behind the time asked from, or a run could
    /// wait forever on it.
    #[test]
    fn every_next_opening_is_open_and_ahead() {
        for (o, c) in [(8.1, 17.7), (0.0, 12.0), (23.9, 0.1), (7.0 / 3.0, 22.0 / 7.0), (12.0, 24.0)] {
            let h = Hours::of(o, c);
            for k in 0..20_000 {
                let t = k as f64 * 7.3;
                let n = h.next_open(t);
                assert!(n >= t && h.is_open(n), "{o}-{c} at {t}: {n}");
            }
        }
    }
}
