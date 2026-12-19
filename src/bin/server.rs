//! The development server on :3030: the shared Rocket app over a checkout's built `web/`.
//!
//! It serves the page from a source checkout (#6). An installed simlab ships no `server`: the
//! desktop app serves the same page in its own process. So with no checkout (`$SIMLAB_ROOT`, or
//! the working directory inside one) it says so by name and exits, instead of answering every
//! page with a 404.

use simlab::fidelity::checkout;
use simlab::serverlib::{app, limits};

fn main() {
    let Some(root) = checkout::root() else {
        eprintln!("Error: {}; the installed app serves the page itself", checkout::needs("the server"));
        std::process::exit(1);
    };
    let web = root.join("web");
    println!("simlab server (Rocket) running on http://127.0.0.1:3030");
    println!("Static files served from {}", web.display());
    println!("⚠️  Cache disabled for development - all responses set Cache-Control: no-store");
    // Rocket's `Error` panics on drop unless inspected, so it is said here.
    if let Err(e) = rocket::execute(app::build(limits::figment(), &web).launch()) {
        eprintln!("Error: the server failed to start: {e}");
        std::process::exit(1);
    }
}
