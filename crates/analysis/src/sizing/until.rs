//! When `--size-lab` stops (issue #32). By default it adds instruments until no kind was ever all
//! busy with a plate waiting. When a whole day's work is released at one instant, someone always
//! waits, so that never comes; what the person asks is the fewest instruments that meet THEIR
//! windows. `--until on-time` stops at the first lab where every window the work states is met,
//! and `--until on-time=95` where each is met at least 95% of the time: the deadlines, and each
//! named step's visits done inside their `expires`, `max_wait` and `due` (`Figures::on_time`).
//! The person states the windows and the share; nothing here grades a lab, and every row is shown.

use super::Figures;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stop {
    /// No kind was ever all busy with a plate waiting.
    NothingShort,
    /// Each stated window met at least this share of the time, 0-100.
    OnTime(f64),
}

impl Stop {
    /// `on-time` or `on-time=P`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let pct = match text.trim().split_once('=') {
            None if text.trim() == "on-time" => 100.0,
            Some(("on-time", p)) => p.trim().parse::<f64>().map_err(|_| format!("--until on-time={p}: not a share"))?,
            _ => return Err(format!("--until {text}: say on-time, or on-time=95")),
        };
        if !(0.0..=100.0).contains(&pct) {
            return Err(format!("--until on-time={pct}: a share from 0 to 100"));
        }
        Ok(Self::OnTime(pct))
    }

    /// Does a lab of these figures meet it? `NothingShort` is decided elsewhere (`shortage.rs`).
    pub fn met(&self, f: &Figures) -> Result<bool, String> {
        let Self::OnTime(pct) = *self else { return Ok(false) };
        if f.on_time.is_empty() {
            return Err("--until on-time needs work that says when it is due: a deadline or due_in, or a named step".into());
        }
        Ok(f.on_time.iter().all(|w| w.pct >= pct - 1e-9))
    }
}

#[cfg(test)]
mod tests {
    use super::Stop;

    #[test]
    fn a_stop_reads_as_a_share() {
        assert_eq!(Stop::parse("on-time"), Ok(Stop::OnTime(100.0)));
        assert_eq!(Stop::parse("on-time=95"), Ok(Stop::OnTime(95.0)));
        assert!(Stop::parse("fast").is_err() && Stop::parse("on-time=120").is_err());
    }
}
