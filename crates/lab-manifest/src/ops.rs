//! How an instrument OPERATES, beyond its class and time (issues #25-#29): when it may start
//! work, and the checks on each such field. Every field is optional; an instrument that states
//! none runs as it always did.

use crate::model::{Capacity, Instrument};

/// A preparation an instrument pays before a run when it has none that is still good: `minutes`
/// long, good for `items` plates (absent: any number), for `lasts` minutes after it is made
/// (absent: for ever), and, with `until_close`, only until its hours close.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    pub minutes: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lasts: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub until_close: bool,
}

/// The operators on shift: `count` people, working `hours` (absent: the lab's hours).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operators {
    pub count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hours: Option<String>,
}

impl Operators {
    pub(crate) fn check(&self) -> Result<(), String> {
        if self.count == 0 {
            return Err("[operators] count must be at least 1".into());
        }
        self.hours.as_deref().map_or(Ok(()), |h| parse_hours(h).map(|_| ()).map_err(|why| format!("[operators] {why}")))
    }
}

impl Setup {
    fn check(&self) -> Result<(), String> {
        if !(self.minutes > 0.0 && self.minutes.is_finite()) {
            return Err(format!("setup minutes {} must be more than 0", self.minutes));
        }
        if self.items == Some(0) {
            return Err("setup items must be at least 1".into());
        }
        match self.lasts {
            Some(l) if !(l > 0.0 && l.is_finite()) => Err(format!("setup lasts {l} must be more than 0 minutes")),
            _ => Ok(()),
        }
    }
}

/// `"HH:MM-HH:MM"` as hours of the day, `(open, close)`. `00:00-24:00` is round the clock, and a
/// close before the open runs past midnight (`22:00-06:00`).
pub fn parse_hours(text: &str) -> Result<(f64, f64), String> {
    let (open, close) = text.split_once('-').ok_or_else(|| format!("hours \"{text}\" must read \"HH:MM-HH:MM\""))?;
    Ok((clock(open.trim(), text)?, clock(close.trim(), text)?))
}

/// `"HH:MM"` as hours, 0 to 24.
fn clock(at: &str, text: &str) -> Result<f64, String> {
    let bad = || format!("hours \"{text}\": \"{at}\" is not a time of day, HH:MM from 00:00 to 24:00");
    let (h, m) = at.split_once(':').ok_or_else(bad)?;
    let (h, m): (u32, u32) = (h.parse().map_err(|_| bad())?, m.parse().map_err(|_| bad())?);
    if m >= 60 || h > 24 || (h == 24 && m > 0) {
        return Err(bad());
    }
    Ok(f64::from(h) + f64::from(m) / 60.0)
}

/// The operational fields of one instrument, checked.
pub(crate) fn check(inst: &Instrument) -> Result<(), String> {
    if let Some(h) = &inst.hours {
        parse_hours(h)?;
    }
    if inst.finish_in_hours && inst.hours.is_none() {
        return Err("finish_in_hours needs the instrument's own hours".into());
    }
    failures(inst)?;
    holds(inst)?;
    inst.setup.as_ref().map_or(Ok(()), Setup::check)?;
    attended(inst)?;
    if let Some(w) = inst.batch_wait.filter(|w| !(*w >= 0.0 && w.is_finite()) || inst.batch.is_none()) {
        return Err(format!("batch_wait {w} must be 0 or more minutes, on an instrument with a batch"));
    }
    match inst.batch {
        Some(0) => Err("batch must be at least 1".into()),
        Some(_) if inst.capacity != Capacity::Multi => Err("batch needs capacity \"multi\": a single instrument takes one plate".into()),
        _ => Ok(()),
    }
}

/// `fail_rate` a probability, `mtbf` positive minutes, `repair` a time.
fn failures(inst: &Instrument) -> Result<(), String> {
    if let Some(r) = inst.fail_rate.filter(|r| !(0.0..=1.0).contains(r)) {
        return Err(format!("fail_rate {r} must be from 0 to 1"));
    }
    if let Some(m) = inst.mtbf.filter(|m| !(*m > 0.0 && m.is_finite())) {
        return Err(format!("mtbf {m} must be a positive number of minutes"));
    }
    inst.repair.as_ref().map_or(Ok(()), |r| r.check().map_err(|why| format!("repair: {why}")))
}

/// `holds` is at least 1 plate and at most [`crate::MOST_HOLDS`], on a storage instrument only.
fn holds(inst: &Instrument) -> Result<(), String> {
    let storage = inst.capacity == Capacity::Single && inst.duration == Some(crate::model::Duration::Short);
    match inst.holds {
        Some(0) => Err("holds must be at least 1 plate".into()),
        Some(h) if h > crate::MOST_HOLDS => Err(format!("holds {h} is more than a run can hold; the most is {}", crate::MOST_HOLDS)),
        Some(_) if !storage => Err("holds is for a storage instrument (single, short)".into()),
        _ => Ok(()),
    }
}

/// `load` and `unload` are 0 or more minutes.
fn attended(inst: &Instrument) -> Result<(), String> {
    for (name, m) in [("load", inst.load), ("unload", inst.unload)] {
        if let Some(m) = m.filter(|m| !(*m >= 0.0 && m.is_finite())) {
            return Err(format!("{name} {m} must be 0 or more minutes"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::parse_hours;

    #[test]
    fn hours_read_as_hours_of_the_day() {
        assert_eq!(parse_hours("06:00-24:00"), Ok((6.0, 24.0)));
        assert_eq!(parse_hours("22:30 - 06:15"), Ok((22.5, 6.25)));
        for bad in ["6-24", "06:00", "25:00-26:00", "06:60-07:00", "24:01-01:00"] {
            assert!(parse_hours(bad).is_err(), "{bad}");
        }
    }
}
