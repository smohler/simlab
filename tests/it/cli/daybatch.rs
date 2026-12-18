//! `--day-batch [MINUTE]` (issue #75): the generated work submitted as one batch. The run prints its
//! makespan beside the mean time to result; a spread week prints none; a minute outside the run,
//! or a batch with an experiment file, is refused by name.

use std::process::{Command, Output};

fn simlab(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_simlab")).args(args).output().expect("simlab runs")
}

fn stdout(args: &[&str]) -> String {
    let out = simlab(args);
    assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn a_batch_run_prints_its_makespan_beside_the_time_to_result() {
    for args in [&["--simple", "--day-batch"][..], &["--simple", "--day-batch", "600"], &["--lab", "labs/small.toml", "--day-batch"]] {
        let out = stdout(args);
        let avg = out.find("Avg time:").expect("the mean time to result");
        let span = out.find("Makespan:").unwrap_or_else(|| panic!("{args:?}: no makespan in\n{out}"));
        assert!(span > avg && out[avg..span].lines().count() == 1, "{args:?}: the makespan follows the mean");
    }
    assert!(stdout(&["--simple", "--day-batch"]).contains("from the batch at minute 480 "), "no minute: the opening, 08:00");
    assert!(stdout(&["--simple", "--day-batch", "600"]).contains("from the batch at minute 600 "));
    assert!(!stdout(&["--simple"]).contains("Makespan:"), "a spread week has no batch");
}

#[test]
fn a_batch_outside_the_run_or_with_a_file_is_refused() {
    let late = simlab(&["--simple", "--day-batch", "20000"]);
    assert!(!late.status.success() && String::from_utf8_lossy(&late.stderr).contains("day_batch = 20000"));
    let file = simlab(&["--simple", "--day-batch", "--experiments", "labs/workcells.json"]);
    assert!(!file.status.success() && String::from_utf8_lossy(&file.stderr).contains("--experiments"));
}
