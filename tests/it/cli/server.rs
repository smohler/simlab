//! The static half of the Rocket server's surface: what `web/` serves on :3030.
//!
//! Trimmed in the merge into `it`: a 404-catcher test that registered its own catcher
//! and then found it was deleted.

use rocket::http::Status;
use rocket::local::blocking::Client;

fn static_file_client() -> Client {
    let rocket = rocket::build()
        .mount("/", rocket::routes![])
        .mount("/", rocket::fs::FileServer::from("web"));
    Client::tracked(rocket).expect("valid rocket instance")
}

#[test]
fn test_static_files() {
    let client = static_file_client();

    // index.html is the only page the refactor/wasm branch serves.
    let response = client.get("/index.html").dispatch();
    assert_eq!(response.status(), Status::Ok);

    // The aux pages were deleted — they must no longer resolve.
    for gone in ["/flowmatch.html", "/model.html", "/doe.html", "/scheduler.html"] {
        let response = client.get(gone).dispatch();
        assert_eq!(response.status(), Status::NotFound, "{gone} should be gone");
    }
}

#[test]
fn test_favicon_is_served_without_io_error() {
    // Regression test: browsers request /favicon.ico unconditionally, and a
    // missing file previously made Rocket log a NotFound I/O error on every
    // page load. The file must exist and resolve via the static FileServer.
    let client = static_file_client();
    let response = client.get("/favicon.ico").dispatch();
    assert_eq!(response.status(), Status::Ok);
    assert!(response.body().is_some(), "favicon.ico should have content");
}

/// An experiment file reaches `/api/simulate` inline, and only past the WASM ceiling, so the
/// server's JSON limit has to clear Rocket's 1 MiB default by a wide margin: with the default,
/// every file the page routed to the server was a 413. The same 2 MiB body against a default
/// Rocket shows the test would catch the limit being dropped.
#[rocket::post("/echo", format = "json", data = "<body>")]
fn echo(body: rocket::serde::json::Json<serde_json::Value>) -> String {
    body.0["experiments"].as_array().map_or(0, Vec::len).to_string()
}

fn post_two_mib(rocket: rocket::Rocket<rocket::Build>) -> Status {
    let client = Client::tracked(rocket.mount("/", rocket::routes![echo])).expect("valid rocket instance");
    let one = r#"{"submit_time":0.0,"samples":3,"steps":[{"kind":"Multi/Short","samples":[0,1,2],"deps":[]}]}"#;
    let body = format!(r#"{{"experiments":[{}]}}"#, vec![one; 2 * 1024 * 1024 / one.len() + 1].join(","));
    assert!(body.len() > 2 * 1024 * 1024);
    client.post("/echo").header(rocket::http::ContentType::JSON).body(body).dispatch().status()
}

#[test]
fn a_file_over_a_mebibyte_is_accepted() {
    assert_eq!(post_two_mib(rocket::custom(simlab::serverlib::limits::figment())), Status::Ok);
    assert_eq!(post_two_mib(rocket::build()), Status::PayloadTooLarge);
}
