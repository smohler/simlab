//! A lab that cannot do the work is refused by name (slice 2-refusal): `class_mix` weights the
//! step classes a generated experiment draws, and a class weighted above 0 that the lab holds no
//! instrument of used to panic in routing (`the lab has no instrument of class ...`).
//!
//! Single runs exit 1 with the reason; a sweep skips the impossible point, says so in one line
//! and finishes; a file workload carries its own classes and ignores the weights.

use std::path::PathBuf;
use std::process::{Command, Output};

/// One hotel and one incubator: neither Multi class.
const TWO: &str = r#"
[[bench]]
name = "B"
instruments = [{ name = "h", capacity = "storage" }, { name = "i", capacity = "single", duration = "long" }, { name = "Bin", capacity = "trash" },
]
"#;

/// One Single/Long step: runs on any lab holding storage, a Single/Long instrument and trash.
const FILE: &str = r#"{ "experiments": [ { "samples": 1,
  "steps": [ { "kind": "Single/Long", "samples": [0], "deps": [], "duration": 20.0 } ] } ] }"#;

fn scratch(name: &str, text: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("simlab-refusal-{}-{name}", std::process::id()));
    std::fs::write(&path, text).expect("temp file");
    path
}

fn simlab(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_simlab")).args(args).output().expect("binary runs")
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// The text names the class and both remedies, and the exit is 1, not a panic (101).
#[test]
fn a_lab_without_a_weighted_class_is_refused_by_name_with_exit_1() {
    let lab = scratch("two.toml", TWO);
    let run = simlab(&["--lab", lab.to_str().unwrap()]);
    assert_eq!(run.status.code(), Some(1), "{}", stderr(&run));
    let e = stderr(&run);
    assert!(e.contains("no Multi/Short instrument"), "{e}");
    assert!(e.contains("add a Multi/Short instrument") && e.contains("step mix (class_mix)") && e.contains("set that weight to 0"), "{e}");
    assert!(!e.contains("panicked"), "{e}");
}

/// The same refusal on the random layout, and the weight at 0 lifts it.
#[test]
fn the_random_layout_is_refused_alike_and_a_zero_weight_lifts_it() {
    let refused = simlab(&["--node-ratios", "0.4,0.4,0,0,0.2"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(stderr(&refused).contains("Multi/Short"), "{}", stderr(&refused));
    let ok = simlab(&["--node-ratios", "0.4,0.4,0,0,0.2", "--class-mix", "1,0,0"]);
    assert!(ok.status.success(), "{}", stderr(&ok));
}

/// The random layout gains Single/Short through `--node-ratios`' sixth share, which its refusal
/// names; with that share a step mix weighting Single/Short runs.
#[test]
fn a_single_short_share_lets_the_random_layout_run_single_short_steps() {
    let refused = simlab(&["--class-mix", "1,1,1,1"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(stderr(&refused).contains("give Single/Short a share of the instrument mix (node_type_ratios)"), "{}", stderr(&refused));
    let ok = simlab(&["--node-ratios", "0.2,0.2,0.2,0.2,0.1,0.1", "--class-mix", "1,1,1,1"]);
    assert!(ok.status.success(), "{}", stderr(&ok));
}

/// A lab with no trash is refused on every route: declared, random, and with a file workload.
#[test]
fn a_lab_with_no_trash_is_refused() {
    let lab = scratch("no-trash.toml", &TWO.replace(r#", { name = "Bin", capacity = "trash" }"#, ""));
    let file = scratch("no-trash.json", FILE);
    let (lab, file) = (lab.to_str().unwrap(), file.to_str().unwrap());
    let random = "0.25,0.25,0.25,0.25,0";
    for args in [&["--lab", lab][..], &["--lab", lab, "--experiments", file], &["--node-ratios", random], &["--node-ratios", random, "--experiments", file]] {
        let run = simlab(args);
        assert_eq!(run.status.code(), Some(1), "{args:?}");
        assert!(stderr(&run).contains("no trash instrument"), "{args:?}: {}", stderr(&run));
    }
}

#[test]
fn a_malformed_class_mix_is_refused() {
    for bad in ["1,2", "0,0,0", "1,-1,1"] {
        let run = simlab(&["--class-mix", bad]);
        assert_eq!(run.status.code(), Some(1), "{bad}: {}", stderr(&run));
    }
}

/// `ipb_num` from 1 to 10 passes through lab sizes that hold no Multi instrument: those
/// points are skipped, each with a line naming it, and the sweep still prints the rest.
#[test]
fn a_sweep_over_ipb_num_skips_the_impossible_points_and_finishes() {
    let run = simlab(&["--sweep", "ipb_num=1:10:1"]);
    assert!(run.status.success(), "{}", stderr(&run));
    let e = stderr(&run);
    assert!(e.contains("Skipping ipb_num=1:"), "{e}");
    assert!(!e.contains("panicked"), "{e}");
    assert!(String::from_utf8_lossy(&run.stdout).contains("Optimal Point"));
}

/// A file workload names its own classes: the weights neither refuse it nor change it.
#[test]
fn a_file_workload_is_unaffected_by_class_mix() {
    let lab = scratch("file-lab.toml", TWO);
    let file = scratch("file.json", FILE);
    let args = |mix: &'static str| {
        vec!["--lab", lab.to_str().unwrap(), "--experiments", file.to_str().unwrap(), "--class-mix", mix]
            .into_iter().map(String::from).collect::<Vec<_>>()
    };
    let run = |mix| {
        let a = args(mix);
        simlab(&a.iter().map(String::as_str).collect::<Vec<_>>())
    };
    let (a, b) = (run("1,1,1"), run("1,0,0"));
    assert!(a.status.success(), "{}", stderr(&a));
    assert!(b.status.success(), "{}", stderr(&b));
    assert_eq!(a.stdout, b.stdout, "the weights changed a file's run");
    assert!(stderr(&a).contains("--class-mix is ignored"), "{}", stderr(&a));
}
