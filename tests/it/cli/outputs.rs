//! Where the CLI writes its files (#72). `-t` and every `--plot` wrote to a hard-coded
//! `~/Downloads`, a folder a server, a container or CI has no reason to hold; they now
//! write to the current directory, as other command-line tools do.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A fresh, empty directory under the target dir, named for `tag`.
fn scratch(tag: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("outputs-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs `simlab args` in `cwd` with `HOME` pointed at `home`.
fn simlab_in(cwd: &Path, home: &Path, args: &[&str]) {
    let out = Command::new(env!("CARGO_BIN_EXE_simlab"))
        .args(args).current_dir(cwd).env("HOME", home).output().expect("simlab runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

fn assert_here_not_home(tag: &str, args: &[&str], file: &str) {
    let (cwd, home) = (scratch(&format!("{tag}-cwd")), scratch(&format!("{tag}-home")));
    std::fs::create_dir_all(home.join("Downloads")).unwrap();
    simlab_in(&cwd, &home, args);
    assert!(cwd.join(file).is_file(), "{file} is not in the current directory");
    assert!(!home.join("Downloads").join(file).exists(), "{file} went to ~/Downloads");
}

#[test]
fn the_template_is_written_to_the_current_directory() {
    assert_here_not_home("template", &["-t"], "simlab_params.json");
}

#[test]
fn a_sweep_plot_is_written_to_the_current_directory() {
    let args = ["--sweep", "fail_rate=0.01,0.02", "--plot"];
    assert_here_not_home("sweep", &args, "sweep_plot.svg");
}
