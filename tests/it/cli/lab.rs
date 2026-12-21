//! `--lab`, end to end: a manifest goes in, the run happens on exactly the instruments it
//! declares, and each instrument works for exactly the time it declares.
//!
//! The load-bearing test is `every_declared_time_is_the_time_the_timetable_shows`. Before
//! `--lab`, every duration in the walk was drawn from a trait BIN (`single_long_time` and
//! friends), so two instruments of one class could not take different times at all.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use simlab::graph::Graph;
use simlab::parameters::Parameters;

const SMALL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/labs/small.toml");
const LARGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/labs/large.toml");

/// Every non-storage instrument fixed, and no two the same: a row's duration then names
/// the instrument that produced it.
const TIMED: &str = r#"
[lab]
name = "Timed"
[[bench]]
name = "One"
instruments = [
  { name = "Hotel",  capacity = "storage", processing_time = 3 },
  { name = "Fast",   capacity = "multi",  duration = "short", processing_time = 11 },
  { name = "Batch",  capacity = "multi",  duration = "long",  processing_time = 47 },
]
[[bench]]
name = "Two"
instruments = [
  { name = "Hold",   capacity = "single", duration = "long", processing_time = 23 },
  { name = "Reader", capacity = "single", duration = "long", processing_time = 7 },
  { name = "Bin", capacity = "trash" },
]
"#;

fn scratch(name: &str, text: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("simlab-lab-{}-{name}", std::process::id()));
    std::fs::write(&path, text).expect("temp file");
    path
}

fn simlab(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_simlab")).args(args).output().expect("binary runs")
}

fn timetable(lab: &Path, extra: &[&str]) -> Vec<serde_json::Value> {
    let tag = lab.file_name().unwrap().to_string_lossy();
    let out = scratch(&format!("schedule-{tag}-{}.json", extra.len()), "");
    let params = scratch("params.json", r#"{ "fail_rate": 0.0, "total_experiments": 60 }"#);
    let mut args = vec!["--lab", lab.to_str().unwrap(), "-p", params.to_str().unwrap(), "--schedule", out.to_str().unwrap()];
    args.extend_from_slice(extra);
    let run = simlab(&args);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap()
}

#[test]
fn both_example_labs_build_the_facility_they_describe() {
    for (path, benches, instruments) in [(SMALL, 3, 14), (LARGE, 12, 192)] {
        let g = Graph::from_lab_file(Path::new(path), &Parameters::default()).expect(path);
        let lab = g.lab.as_ref().unwrap();
        assert_eq!((lab.benches.len(), g.nodes.len()), (benches, instruments), "{path}");
        assert!(g.nodes.iter().all(|n| n.name.is_some() && n.processing.is_some()), "{path}");
    }
}

#[test]
fn a_lab_run_says_which_lab_and_reports_results() {
    let run = simlab(&["--lab", SMALL]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("Lab: Small Screening Lab (3 benches, 14 instruments"), "{stdout}");
    assert!(stdout.contains("Completed:"), "{stdout}");
}

/// The banner names the types the lab measures at, and `-v` counts every class the lab holds
/// (its two Single/Short readers and its storage too) and states each instrument's type (#130).
/// Before, neither showed, and `-v` counted the readers nowhere.
#[test]
fn a_lab_run_says_where_it_measures_and_counts_every_class() {
    let run = simlab(&["--lab", SMALL, "-v"]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(stdout.contains("instruments); measures on Plate reader, Imager"), "{stdout}");
    assert!(stdout.contains("  Single/Short:   2\n") && stdout.contains("  Storage:        3\n"), "{stdout}");
    assert!(stdout.lines().any(|l| l.contains("Absorbance Reader") && l.contains("Single/Short Plate reader")), "{stdout}");
}

/// A fixed (default 1x1) workload and a widened one. Both walk a plan drawn at arrival since
/// rebuild slice 4, whose figures scale each instrument's own draw (`Graph::served_on`); this
/// pins that a lab instrument's stated time is the time it runs when the class bin is the
/// default constant. The next test pins the same for a declared distribution.
#[test]
fn every_declared_time_is_the_time_the_timetable_shows() {
    let lab = scratch("timed.toml", TIMED);
    let want = [("Fast", 11.0), ("Batch", 47.0), ("Hold", 23.0), ("Reader", 7.0)];
    for extra in [&[][..], &["--samples-max", "3", "--steps-max", "4"][..]] {
        let rows = timetable(&lab, extra);
        for (name, minutes) in want {
            let mine: Vec<f64> = rows
                .iter()
                .filter(|r| r["instrument"] == name)
                .map(|r| r["end"].as_f64().unwrap() - r["start"].as_f64().unwrap())
                .collect();
            assert!(!mine.is_empty(), "{name} never ran ({extra:?})");
            assert!(mine.iter().all(|d| (d - minutes).abs() < 1e-9), "{name} {extra:?}: {mine:?}");
        }
    }
}

/// A declared DISTRIBUTION is what the instrument runs, not its mean. Rebuild slice 4 first
/// scaled every planned figure by the instrument's mean over the class bin's, so with the bins at
/// their default constants a handler declared `uniform(5, 60)` ran every visit at exactly 32.5
/// minutes. The walk now draws the instrument's own time at the visit, scaled by where the
/// arrival's plan drew against the bin (`Graph::served_on`).
#[test]
fn a_declared_distribution_is_drawn_at_each_visit_not_its_mean() {
    let text = TIMED.replace("processing_time = 11", r#"processing_time = { distribution = "uniform", min = 5.0, max = 60.0 }"#);
    let rows = timetable(&scratch("spread.toml", &text), &["--samples-max", "3", "--steps-max", "4"]);
    let mut fast: Vec<f64> = rows
        .iter()
        .filter(|r| r["instrument"] == "Fast")
        .map(|r| r["end"].as_f64().unwrap() - r["start"].as_f64().unwrap())
        .collect();
    fast.sort_by(f64::total_cmp);
    fast.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    assert!(fast.len() > 10, "a uniform(5, 60) instrument ran {} distinct durations: {fast:?}", fast.len());
    let (lo, hi) = (fast[0], fast[fast.len() - 1]);
    assert!(lo >= 5.0 - 1e-9 && hi <= 60.0 + 1e-9, "outside the declared range: {lo}..{hi}");
    assert!(lo < 15.0 && hi > 50.0, "the draws do not span the declared range: {lo}..{hi}");
}

#[test]
fn a_slower_instrument_makes_a_slower_lab() {
    let run = |reader: u32| {
        let text = TIMED.replace("processing_time = 7", &format!("processing_time = {reader}"));
        let m = lab_manifest::parse(&text).unwrap();
        let p = Parameters { fail_rate: 0.0, total_experiments: 200, ..Default::default() };
        let g = Graph::from_lab(&m, &p).unwrap();
        // Drawn as `--lab` draws it: the plan is the parameters' own.
        let ev = simlab::demand::generate(&p, 5);
        simlab::engine::run(&g, &p, &ev, 5, &simlab::scheduler::Random).avg_time
    };
    let (quick, slow) = (run(7), run(90));
    assert!(slow > quick + 10.0, "a 90-minute reader must cost time: {quick} vs {slow}");
}

#[test]
fn modes_that_build_their_own_facility_are_refused_by_name() {
    for (extra, needle) in [
        (&["--sweep", "fail_rate=0.01,0.1"][..], "--sweep"),
        (&["--bench", "quick"][..], "--bench"),
        (&["--fidelity", "cloud"][..], "--fidelity cloud"),
    ] {
        let mut args = vec!["--lab", SMALL];
        args.extend_from_slice(extra);
        let run = simlab(&args);
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert_eq!(run.status.code(), Some(1), "{extra:?}: {stderr}");
        assert!(stderr.contains("--lab") && stderr.contains(needle), "{extra:?}: {stderr}");
    }
}

#[test]
fn a_bad_manifest_is_refused_naming_the_file_and_the_instrument() {
    let bad = scratch("bad.toml", "[[bench]]\nname = \"B\"\ninstruments = [{ name = \"LH\", capacity = \"multi\" }]");
    let run = simlab(&["--lab", bad.to_str().unwrap()]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert_eq!(run.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains(bad.to_str().unwrap()) && stderr.contains("'LH'") && stderr.contains("duration"), "{stderr}");
}

/// The smallest walkable lab holds neither Multi class, and a widened workload used to
/// generate DAG steps for both. Those steps panicked the scheduler (`no nodes of traits`) until
/// generated DAGs were fitted to the lab; found by the web editor, where the page's own workload
/// is wide. A plan no longer looks at the lab (slice 1-workload), so the person's `class_mix`
/// names what the lab holds: here Single/Long only.
#[test]
fn a_lab_without_multi_instruments_runs_a_generated_workload() {
    let bare = scratch("bare.toml", "[[bench]]\nname = \"B\"\ninstruments = [\
        { name = \"H\", capacity = \"storage\" }, { name = \"R\", capacity = \"single\", duration = \"long\" }, { name = \"B\", capacity = \"trash\" }]");
    let mix = scratch("bare-mix.json", r#"{"class_mix": [1, 0, 0]}"#);
    let run = simlab(&["--lab", bare.to_str().unwrap(), "--params", mix.to_str().unwrap(), "--samples-max", "3", "--steps-max", "3"]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// `--lab` with `--experiments`: a step on a class the lab lacks is refused by name, the way
/// the web app refuses it, instead of reaching the scheduler and panicking (`no nodes of
/// traits`). The same file with a class the lab holds runs.
#[test]
fn an_experiment_step_on_a_class_the_lab_lacks_is_refused_not_a_panic() {
    let lab = scratch("nomultilong.toml", "[[bench]]\nname = \"B\"\ninstruments = [\
        { name = \"H\", capacity = \"storage\" }, { name = \"R\", capacity = \"single\", duration = \"long\" }, \
        { name = \"L\", capacity = \"multi\", duration = \"short\" }, { name = \"B\", capacity = \"trash\" }]");
    let file = |kind: &str| format!(r#"{{"experiments":[{{"samples":1,"steps":[{{"kind":"{kind}","samples":[0],"deps":[]}}]}}]}}"#);
    let bad = scratch("needs-multilong.json", &file("Multi/Long"));
    let run = simlab(&["--lab", lab.to_str().unwrap(), "--experiments", bad.to_str().unwrap()]);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert_eq!(run.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("needs a Multi/Long instrument, and this lab has none") && !stderr.contains("panicked"), "{stderr}");
    let good = scratch("held-class.json", &file("Multi/Short"));
    let run = simlab(&["--lab", lab.to_str().unwrap(), "--experiments", good.to_str().unwrap()]);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}
