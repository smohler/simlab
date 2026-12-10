//! The Rocket app, running in this process on an ephemeral loopback port.

use rocket::fairing::AdHoc;
use simlab::serverlib::{app, limits};
use std::path::Path;
use std::sync::mpsc;

/// The configuration the window's server runs with. Merged AFTER `limits::figment()` so that
/// a `Rocket.toml` in the checkout (port 3030) and a stray `ROCKET_PORT` cannot win: the
/// desktop app must never fight the server for its port. Rocket's own signal handling is off
/// because the app, not Rocket, decides when the process ends.
fn figment(web_limits: rocket::figment::Figment) -> rocket::figment::Figment {
    web_limits
        .merge(("address", "127.0.0.1"))
        .merge(("port", 0))
        .merge(("shutdown.ctrlc", false))
        .merge(("shutdown.signals", Vec::<String>::new()))
        .merge(("log_level", "off"))
        .merge(("cli_colors", false))
}

/// Start the app serving `web` and return the port it bound. The server runs on its own
/// thread for the life of the process, so a launch failure is reported through the channel
/// rather than left on a thread nobody joins.
pub fn start(web: &Path) -> Result<u16, String> {
    let (tx, rx) = mpsc::channel();
    let web = web.to_path_buf();
    std::thread::spawn(move || {
        let ready = tx.clone();
        let rocket = app::build(figment(limits::figment()), &web).attach(AdHoc::on_liftoff(
            "report the port",
            move |r| {
                Box::pin(async move {
                    let _ = ready.send(Ok(r.config().port));
                })
            },
        ));
        // Rocket's `Error` panics on drop unless inspected, so it is turned into text here.
        if let Err(e) = rocket::execute(rocket.launch()) {
            let _ = tx.send(Err(format!("the local server failed to start: {e}")));
        }
    });
    rx.recv().map_err(|_| "the local server stopped before it started".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;

    fn web_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("simlab-backend-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn get_health(port: u16) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        s.write_all(b"GET /health HTTP/1.0\r\n\r\n").expect("write");
        let mut out = String::new();
        s.read_to_string(&mut out).expect("read");
        out
    }

    #[test]
    fn it_binds_an_ephemeral_port_and_answers() {
        let port = start(&web_dir()).expect("starts");
        assert!(port != 0 && port != 3030, "port {port}");
        let said = get_health(port);
        assert!(said.starts_with("HTTP/1.0 200") && said.ends_with("OK"), "{said}");
    }

    /// Issue #64: the window states the server's own CSP, so the two cannot drift apart. It
    /// was `null` before the fix.
    #[test]
    fn the_window_states_the_servers_csp() {
        let conf = include_str!("../tauri.conf.json");
        assert!(conf.contains(&format!("\"csp\": \"{}\"", app::CSP)), "tauri.conf.json must carry app::CSP");
    }

    #[test]
    fn two_starts_get_different_ports() {
        let a = start(&web_dir()).expect("first");
        let b = start(&web_dir()).expect("second");
        assert_ne!(a, b);
    }
}
