//! The working directory and the web directory the app serves from.
//!
//! The fleet bridge finds the repo through `$SIMLAB_ROOT` or the cwd, and keeps its state in
//! `target/fleet` relative to it, but Finder starts an app in `/`. So the app picks a home
//! first and changes into it before the backend starts.
//!
//! An installed app has no checkout (#6): the checkout a release was built from is the build
//! machine's path, which holds no marker on any other Mac, so its home is the data directory.
//! Its server then answers `/api/host` with no checkout, and the page hides Deploy and Logs.

use simlab::fidelity::checkout::MARKER;
use std::path::{Path, PathBuf};

/// `$SIMLAB_ROOT`, else the checkout this binary was built from when it still holds the
/// bridge's marker, else the per-user data directory.
pub fn choose(env: Option<PathBuf>, checkout: &Path, data: PathBuf) -> PathBuf {
    if let Some(root) = env {
        return root;
    }
    if checkout.join(MARKER).is_file() {
        return checkout.to_path_buf();
    }
    data
}

/// Where the static files are: the checkout's `web/` in a debug build, else the bundle's
/// resources. A directory without `render.js` was never built, and the error says how.
pub fn web(is_dev: bool, resources: &Path, checkout: &Path) -> Result<PathBuf, String> {
    let dir = if is_dev { checkout.join("web") } else { resources.join("web") };
    if dir.join("render.js").is_file() {
        return Ok(dir);
    }
    Err(format!("{} has no render.js; run `just build` first", dir.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("simlab-home-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    fn checkout(name: &str) -> PathBuf {
        let dir = scratch(name);
        std::fs::create_dir_all(dir.join("deploy")).expect("deploy dir");
        std::fs::write(dir.join(MARKER), "").expect("marker");
        dir
    }

    #[test]
    fn the_environment_wins_over_everything() {
        let root = checkout("env");
        let got = choose(Some("/elsewhere".into()), &root, "/data".into());
        assert_eq!(got, PathBuf::from("/elsewhere"));
    }

    #[test]
    fn a_checkout_with_the_marker_is_the_home() {
        let root = checkout("marked");
        assert_eq!(choose(None, &root, "/data".into()), root);
    }

    #[test]
    fn a_directory_without_the_marker_falls_back_to_the_data_dir() {
        let bare = scratch("bare");
        assert_eq!(choose(None, &bare, "/data".into()), PathBuf::from("/data"));
    }

    #[test]
    fn a_built_web_directory_is_found_in_dev_and_in_the_bundle() {
        let dev = scratch("dev");
        std::fs::create_dir_all(dev.join("web")).unwrap();
        std::fs::write(dev.join("web/render.js"), "").unwrap();
        assert_eq!(web(true, Path::new("/none"), &dev), Ok(dev.join("web")));
        assert_eq!(web(false, &dev, Path::new("/none")), Ok(dev.join("web")));
    }

    #[test]
    fn an_unbuilt_web_directory_names_the_file_and_the_fix() {
        let empty = scratch("unbuilt");
        let e = web(true, Path::new("/none"), &empty).expect_err("no render.js");
        assert!(e.contains("render.js") && e.contains("just build"), "{e}");
    }
}
