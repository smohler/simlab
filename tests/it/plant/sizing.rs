//! Issue #32: sizing stops where the person's own windows are met, one kind at a time if asked.

use super::LAB;
use simlab::parameters::Parameters;
use simlab::sizing::{bykind, grow, Stop, Week};

/// 50 plates imaged daily for 3 days, each day's image expiring at the end of its day. One
/// 30-minute imager images 48 a day, so 2 a day expire (96% on time); two image all 50.
fn file() -> String {
    let plate = r#"{"samples":1,"measure":[],"repeat":{"every":1440,"times":3},
        "steps":[{"name":"image","kind":"Single/Long","samples":[0],"deps":[],"release_at":0,"expires":1440}]}"#;
    format!(r#"{{"experiments":[{}]}}"#, vec![plate; 50].join(","))
}

fn week<'a>(params: &'a Parameters, text: &'a str, lab: &'a lab_manifest::Manifest) -> Week<'a> {
    Week { params, experiments: Some(text), lab: Some(lab), seed: 1 }
}

/// One imager per bench, then two: `on-time` (every window met) stops at two, `on-time=95` at
/// one, whose 96% is enough by the person's own share.
#[test]
fn one_kind_grows_until_the_stated_share_is_met() {
    let (params, text, lab) = (Parameters { fail_rate: 0.0, ..crate::harness::round_the_clock() }, file(), lab_manifest::parse(LAB).unwrap());
    let imagers = |stop: Stop| {
        let mut rows = Vec::new();
        let ended = bykind::grow(&week(&params, &text, &lab), "Imager", (20, stop), |r| rows.push((r.kinds[0].instruments, r.figures.on_time[0].pct))).unwrap();
        (ended, rows)
    };
    assert_eq!(imagers(Stop::OnTime(100.0)), (grow::Ended::OnTime, vec![(1, 96.0), (2, 100.0)]));
    assert_eq!(imagers(Stop::OnTime(95.0)).1, vec![(1, 96.0)]);
}

/// Growing every kind from one of each, the busiest short kind first: the person's windows stop
/// it at the second imager. Without `--until`, it grows past them: someone always waits at 06:00.
#[test]
fn the_whole_lab_grows_until_on_time_and_not_past_it() {
    let (params, text, lab) = (Parameters { fail_rate: 0.0, ..crate::harness::round_the_clock() }, file(), lab_manifest::parse(LAB).unwrap());
    let mut rows = Vec::new();
    let ended = grow::grow_until(&week(&params, &text, &lab), 20, Stop::OnTime(100.0), |r| rows.push(r)).unwrap();
    assert_eq!(ended, grow::Ended::OnTime);
    let last = rows.last().unwrap();
    assert_eq!(last.figures.on_time[0].pct, 100.0);
    let mut plain = 0;
    grow::grow(&week(&params, &text, &lab), 20, |_| plain += 1).unwrap();
    assert!(plain > rows.len(), "{plain} labs without a stop, {} with it", rows.len());
}

/// Staffed 8 to 18: E0, submitted at midnight, waits for the 08:00 opening, 480 minutes with the
/// lab closed and nothing of it at work; E1, at 10:00, starts at once and is done by noon. The
/// mean minutes waited for people are (480 + 0) / 2. Round the clock, none.
#[test]
fn a_lab_says_how_long_its_experiments_waited_for_people() {
    let one = |at: f64| format!(r#"{{"samples":1,"measure":[],"submit_time":{at},"steps":[{{"name":"image","kind":"Single/Long","samples":[0],"deps":[],"duration":30}}]}}"#);
    let text = format!(r#"{{"experiments":[{},{}]}}"#, one(0.0), one(600.0));
    let lab = lab_manifest::parse(LAB).unwrap();
    let closed = |params: Parameters| grow::step(&week(&params, &text, &lab), &[], 20).unwrap().rung.figures.closed_wait;
    let day = Parameters { fail_rate: 0.0, open_hour: 8.0, close_hour: 18.0, ..crate::harness::round_the_clock() };
    assert_eq!(closed(day), 240.0);
    assert_eq!(closed(Parameters { fail_rate: 0.0, ..crate::harness::round_the_clock() }), 0.0);
}
