//! The simlab desktop app: the web UI in a window, served by the same Rocket app as the
//! `server` binary, running in this process on an ephemeral loopback port.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backend;
mod home;
mod menu;
mod window;

use std::path::{Path, PathBuf};
use tauri::{App, Manager, RunEvent};

/// The checkout this binary was built from.
fn checkout() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The per-user data directory, created: the home of last resort.
fn data_dir(app: &App) -> Result<PathBuf, String> {
    let data = app.path().app_data_dir().map_err(|e| format!("no data directory: {e}"))?;
    std::fs::create_dir_all(&data).map_err(|e| format!("cannot create {}: {e}", data.display()))?;
    Ok(data)
}

/// Choose the home and move into it. The fleet bridge looks for itself relative to the working
/// directory, and Finder starts an app in `/`, so this runs before the backend starts.
fn enter_home(app: &App) -> Result<(), String> {
    let env = std::env::var_os("SIMLAB_ROOT").map(PathBuf::from);
    let cwd = home::choose(env, &checkout(), data_dir(app)?);
    std::env::set_current_dir(&cwd).map_err(|e| format!("cannot enter {}: {e}", cwd.display()))
}

/// Start the server on the built web files and return its port.
fn serve(app: &App) -> Result<u16, String> {
    let resources = app.path().resource_dir().map_err(|e| format!("no resource directory: {e}"))?;
    backend::start(&home::web(cfg!(debug_assertions), &resources, &checkout())?)
}

fn setup(app: &mut App) -> Result<(), String> {
    enter_home(app)?;
    let port = serve(app)?;
    menu::install(app.handle(), port)?;
    window::open(app.handle(), port)
}

/// The app's configuration as Tauri compiled it in. Its package version is the About box's
/// (`Menu::default`): `tauri.conf.json` states none, so Tauri takes this crate's, which is the
/// workspace's (#5).
fn context() -> tauri::Context {
    tauri::generate_context!()
}

fn main() {
    let built = tauri::Builder::default()
        .setup(|app| setup(app).or_else(|why| fail(&why)))
        .build(context());
    let app = built.unwrap_or_else(|e| fail(&e.to_string()));
    app.run(|_, event| {
        // Quitting runs neither `Drop` nor a signal handler, so a fleet this run brought up
        // would be left holding port 8000.
        if let RunEvent::Exit = event {
            simlab::fidelity::release();
        }
    });
}

/// A setup failure in a windowless app would otherwise vanish, so say why and exit nonzero.
fn fail(why: &str) -> ! {
    eprintln!("simlab: {why}");
    std::process::exit(1)
}

#[cfg(test)]
mod tests {
    /// `[workspace.package] version` in the root `Cargo.toml`: the one version source (#5).
    fn workspace_version() -> String {
        let toml = include_str!("../../../Cargo.toml");
        let package = toml.split("[workspace.package]").nth(1).expect("a [workspace.package] table");
        let line = package.lines().find(|l| l.starts_with("version = ")).expect("its version");
        line["version = ".len()..].trim_matches('"').to_string()
    }

    /// The About box shows the package version Tauri compiled in, and that is the workspace's.
    #[test]
    fn the_about_box_shows_the_workspace_version() {
        assert_eq!(super::context().package_info().version.to_string(), workspace_version());
    }

    /// The identifier names the app's data directory and its WebKit storage, so it is one under a
    /// domain the project holds, and cannot change painlessly once the app is installed.
    #[test]
    fn the_bundle_identifier_is_the_projects_own() {
        assert_eq!(super::context().config().identifier, "io.github.smohler.simlab");
    }

    /// The CLI ships inside the app (#8): the bundle overlay names it as an external binary, which
    /// Tauri puts in `Contents/MacOS/simlab`, beside the app's own binary, which is named otherwise.
    #[test]
    fn the_cli_ships_beside_the_app_binary() {
        let overlay = include_str!("../tauri.bundle.conf.json");
        assert!(overlay.contains(r#""externalBin": ["binaries/simlab"]"#), "{overlay}");
        assert_ne!(env!("CARGO_BIN_NAME"), "simlab");
    }

    /// macOS 15 at least: Homebrew bottles OR-tools and the libraries it loads for macOS 15 and
    /// later only, built to need it, and the app carries them (the release workflow fails if any
    /// image in the bundle needs a newer macOS than this; the cask's `depends_on macos:` says the
    /// same, #10). The hardened runtime is left at Tauri's default, on (the ad hoc build drops it
    /// again, `scripts/frameworks.sh`), and there is no entitlements file: the web content runs in
    /// WebKit's own processes, so the app asks for nothing Tauri does not. Read from the files the
    /// bundler reads: the compiled-in context carries Tauri's defaults for the bundle's macOS
    /// settings, not these.
    #[test]
    fn the_bundle_targets_macos_15_with_the_hardened_runtime_and_no_entitlements() {
        let configs = [include_str!("../tauri.conf.json"), include_str!("../tauri.bundle.conf.json")];
        assert!(configs[0].contains(r#""minimumSystemVersion": "15.0""#), "{}", configs[0]);
        for text in configs {
            assert!(!text.contains("hardenedRuntime") && !text.contains("entitlements"), "{text}");
        }
    }
}
