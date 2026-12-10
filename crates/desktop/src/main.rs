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

fn main() {
    let built = tauri::Builder::default()
        .setup(|app| setup(app).or_else(|why| fail(&why)))
        .build(tauri::generate_context!());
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
