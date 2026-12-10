//! Issue #27: a step's completion releases derived work of its own.

use crate::harness::run;

/// An imager (30), a feeder (20) and an analyzer (60), no transit.
const LAB: &str = r#"
[lab]
name = "Derived"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "Bay"
instruments = [
  { name = "Incubator", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Imager", capacity = "single", duration = "long", processing_time = 30.0 },
  { name = "Feeder", capacity = "multi", duration = "short", processing_time = 20.0 },
  { name = "Analyzer", capacity = "multi", duration = "long", processing_time = 60.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// A plate imaged then fed; the feed spawns its spent media as an experiment of its own, due
/// 120 minutes after it is collected. `feed` is extra fields on the feed step.
fn plate(feed: &str) -> String {
    format!(r#"{{"samples":1,"measure":[],"steps":[
        {{"kind":"incubate","samples":[0],"deps":[]}},
        {{"kind":"liquid","samples":[0],"deps":[0]{feed},"spawns":{{"name":"media","samples":1,"measure":[],"due_in":120,
            "steps":[{{"kind":"liquidslow","samples":[0],"deps":[]}}]}}}}]}}"#)
}

/// Worked by hand: retrieved 0-3, imaged 3-33, fed 33-53. The media arrives at 53; the plate's
/// return (53-54) is first at the incubator, then the media's retrieval (54-57); analyzed
/// 57-117 and stored by 118, within its 120 minutes (due at 173). The plate went home at 53, not
/// with its media.
#[test]
fn a_feed_releases_its_media_as_an_experiment_of_its_own() {
    let r = run("fcfs", LAB, &format!(r#"{{"experiments":[{}]}}"#, plate("")));
    assert_eq!(r.at("Analyzer")[0].start, 57.0);
    let media = r.results.experiments.iter().find(|o| o.path.experiment_id == 1).expect("the media's outcome");
    assert_eq!((media.requested, media.backlog_time), (53.0, 0.0));
    assert_eq!((r.results.deadlines.with, r.results.deadlines.met, r.results.completed), (1, 1, 2));
    assert_eq!(r.results.by_experiment.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["media"]);
}

/// Two plates whose feeds are both released at 100 and expire 10 minutes later: A is fed
/// 100-120, B's feed expires at 110, so B's media never exists: cancelled and counted apart, and
/// the run still ends with the other three done.
#[test]
fn a_feed_never_performed_cancels_its_media() {
    let p = plate(r#","release_at":100,"expires":10"#);
    let r = run("fcfs", LAB, &format!(r#"{{"experiments":[{p},{p}]}}"#));
    assert_eq!((r.results.cancelled, r.results.expired, r.results.completed, r.results.total), (1, 1, 3, 3));
    assert_eq!(r.at("Analyzer").len(), 1);
}
