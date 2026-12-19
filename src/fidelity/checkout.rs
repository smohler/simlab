//! Whether this process has a source checkout to work from (#6).
//!
//! The container fleet is built and driven from a checkout: the `netbridge` binary, the
//! `deploy/fleet.Dockerfile` whose directory is the image's build context, and `target/fleet/`
//! for the fleet's state and archive. An installed CLI or app has none of them, so everything
//! that would spawn the bridge asks here first and, without a checkout, says by name what needs
//! one instead of failing later on a missing file. The served page asks too (`GET /api/host`)
//! and hides Deploy and Logs, as the static page does.

use std::path::{Path, PathBuf};

/// Names a checkout from anywhere. The bridge reads the same variable (`net/bridge`,
/// `cluster::ROOT_ENV`), so both sides agree on the root.
pub const ROOT_ENV: &str = "SIMLAB_ROOT";

/// The file that marks a checkout: the fleet's Dockerfile, the one the bridge looks for
/// (`net/bridge`, `cluster::DOCKERFILE`).
pub const MARKER: &str = "deploy/fleet.Dockerfile";

/// Where a checkout comes from.
pub const CLONE: &str = "git clone https://github.com/smohler/simlab";

/// `env` (the value of [`ROOT_ENV`]) when it is set, else the nearest of `cwd` and its parents
/// holding [`MARKER`]: the order the bridge itself follows to find its root.
pub fn find(env: Option<PathBuf>, cwd: &Path) -> Option<PathBuf> {
    if env.is_some() {
        return env;
    }
    cwd.ancestors().find(|d| d.join(MARKER).is_file()).map(Path::to_path_buf)
}

/// This process's checkout, if it has one. An empty [`ROOT_ENV`] counts as unset.
pub fn root() -> Option<PathBuf> {
    let env = std::env::var_os(ROOT_ENV).filter(|v| !v.is_empty()).map(PathBuf::from);
    let cwd = std::env::current_dir().unwrap_or_default();
    find(env, &cwd)
}

/// The refusal for `what` when there is no checkout, naming where one comes from and how to
/// point at it.
pub fn needs(what: &str) -> String {
    format!("{what} needs a source checkout ({CLONE}); set {ROOT_ENV} to use one")
}

/// This process's checkout, or [`needs`]`(what)`.
pub fn require(what: &str) -> Result<PathBuf, String> {
    root().ok_or_else(|| needs(what))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("simlab-checkout-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("a/b")).expect("scratch dir");
        dir
    }

    #[test]
    fn the_variable_wins_wherever_the_process_is() {
        let bare = scratch("env");
        assert_eq!(find(Some("/elsewhere".into()), &bare), Some(PathBuf::from("/elsewhere")));
    }

    #[test]
    fn a_marked_directory_above_the_cwd_is_the_checkout() {
        let root = scratch("marked");
        std::fs::create_dir_all(root.join("deploy")).unwrap();
        std::fs::write(root.join(MARKER), "").unwrap();
        assert_eq!(find(None, &root.join("a/b")), Some(root));
    }

    #[test]
    fn no_marker_and_no_variable_is_no_checkout() {
        let bare = scratch("bare");
        assert_eq!(find(None, &bare.join("a")), None);
    }

    #[test]
    fn the_refusal_names_what_the_clone_and_the_variable() {
        let why = needs("--deploy");
        assert!(why.starts_with("--deploy needs a source checkout (git clone https://github.com/smohler/simlab)"), "{why}");
        assert!(why.ends_with("set SIMLAB_ROOT to use one"), "{why}");
    }
}
