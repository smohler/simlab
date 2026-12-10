use simlab::serverlib::{app, limits};
use std::path::Path;

#[rocket::launch]
fn rocket() -> _ {
    println!("simlab server (Rocket) running on http://127.0.0.1:3030");
    println!("Static files served from web/");
    println!("⚠️  Cache disabled for development - all responses set Cache-Control: no-store");

    app::build(limits::figment(), Path::new("web"))
}
