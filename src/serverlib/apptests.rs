//! The shared app through Rocket's local client, over a temporary web directory: the routes the
//! desktop window and the server both depend on.

use super::*;
use rocket::http::Status;
use rocket::local::blocking::Client;

fn web_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("simlab-app-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp web dir");
    std::fs::write(dir.join("index.html"), "static body").expect("write file");
    dir
}

fn client(name: &str) -> Client {
    let dir = web_dir(name);
    Client::tracked(build(rocket::Config::figment(), &dir)).expect("valid app")
}

#[test]
fn health_is_ok_and_never_cached() {
    let client = client("health");
    let response = client.get("/health").dispatch();
    assert_eq!(response.status(), Status::Ok);
    let cache = response.headers().get_one("Cache-Control").expect("header");
    assert!(cache.starts_with("no-store"), "{cache}");
    assert_eq!(response.into_string().as_deref(), Some("OK"));
}

#[test]
fn the_console_answers() {
    let client = client("console");
    let local = std::net::SocketAddr::from(([127, 0, 0, 1], 50_000));
    assert_eq!(client.get("/api/console").remote(local).dispatch().status(), Status::Ok);
}

#[test]
fn a_missing_path_gets_the_plain_404() {
    let client = client("missing");
    let response = client.get("/nothing/here").dispatch();
    assert_eq!(response.status(), Status::NotFound);
    assert_eq!(response.into_string().as_deref(), Some("404 Not Found"));
}

#[test]
fn a_file_in_the_web_directory_is_served() {
    let client = client("file");
    let response = client.get("/index.html").dispatch();
    assert_eq!(response.into_string().as_deref(), Some("static body"));
}

/// Issue #64: the page and the API both carry the CSP and `nosniff`, and may not be framed.
/// Before the fix no response carried either.
#[test]
fn every_response_carries_the_security_headers() {
    let client = client("headers");
    for path in ["/index.html", "/api/console", "/api/deploy", "/nothing/here"] {
        let response = client.get(path).dispatch();
        assert_eq!(response.headers().get_one("Content-Security-Policy"), Some(CSP), "{path}");
        assert_eq!(response.headers().get_one("X-Content-Type-Options"), Some("nosniff"), "{path}");
    }
    assert!(CSP.contains("frame-ancestors 'none'") && CSP.contains("'wasm-unsafe-eval'"));
}

/// Issue #6: the page learns whether this host can bring a fleet up. An installed app has no
/// checkout and says so; the tests run in one, and say that.
#[test]
fn the_host_says_whether_it_has_a_checkout() {
    assert_eq!(host_info(None), HostInfo { checkout: false });
    assert_eq!(host_info(Some(Path::new("/repo"))), HostInfo { checkout: true });
    let said = client("host").get("/api/host").dispatch().into_string();
    assert_eq!(said.as_deref(), Some(r#"{"checkout":true}"#));
}
