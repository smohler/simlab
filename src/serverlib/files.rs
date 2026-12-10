//! The static files the pages load, and nothing else (issue #64). `FileServer::from("web")`
//! served the whole `web/` tree: `node_modules/`, the TypeScript sources, the tests, the lock
//! file. Now the root answers only the built pages and bundles in [`FILES`], and three folders
//! in [`DIRS`] are served whole because everything in them is built output (or the shipped
//! font). Anything else under `web/` is a 404, as a missing file always was.
//!
//! Every folder is mounted with `Options::Missing`: a clean checkout has no `dist/` or `pkg/`
//! until `just build`, and the server must still start (the API needs neither).

use rocket::fs::{FileServer, NamedFile, Options};
use rocket::{Build, Rocket, State, get, routes};
use std::path::{Path, PathBuf};

/// The files at the root a page asks for: the two pages, the icon, the three bundles and the
/// wasm the bundles fetch beside themselves (`new URL("simlab_wasm_bg.wasm", import.meta.url)`).
pub const FILES: [&str; 7] =
    ["index.html", "docs.html", "favicon.ico", "render.js", "analysis.js", "docs.js", "simlab_wasm_bg.wasm"];

/// The folders served whole: the shipped font, the built stylesheet, the wasm package.
pub const DIRS: [&str; 3] = ["fonts", "dist", "pkg"];

/// Where the files are.
struct Web(PathBuf);

#[get("/")]
async fn index(web: &State<Web>) -> Option<NamedFile> {
    NamedFile::open(web.0.join("index.html")).await.ok()
}

#[get("/<name>")]
async fn file(name: &str, web: &State<Web>) -> Option<NamedFile> {
    if !FILES.contains(&name) {
        return None;
    }
    NamedFile::open(web.0.join(name)).await.ok()
}

/// `rocket`, serving [`FILES`] and [`DIRS`] out of `web`.
pub fn mount(rocket: Rocket<Build>, web: &Path) -> Rocket<Build> {
    let rocket = rocket.manage(Web(web.to_path_buf())).mount("/", routes![index, file]);
    DIRS.iter().fold(rocket, |r, d| r.mount(format!("/{d}"), FileServer::new(web.join(d), Options::Missing)))
}

// Inline: `serverlib/` is at its file limit.
#[cfg(test)]
mod tests {
    use rocket::http::Status;
    use rocket::local::blocking::Client;

    /// A `web/` with a built page and bundle, a font, and what must never be served.
    fn web() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("simlab-files-{}", std::process::id()));
        for (path, body) in [
            ("index.html", "page"), ("render.js", "bundle"), ("fonts/a.woff2", "font"), ("pkg/simlab_wasm.js", "glue"),
            ("package.json", "{}"), ("bun.lock", "lock"), ("node_modules/x/index.js", "dep"), ("apps/render/index.ts", "src"),
        ] {
            std::fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
            std::fs::write(dir.join(path), body).unwrap();
        }
        dir
    }

    /// The built files are served; the sources, the lock file and `node_modules` are not.
    /// Before the fix every one of the refused paths answered 200.
    #[test]
    fn only_the_built_artifacts_are_served() {
        let client = Client::tracked(crate::serverlib::app::build(rocket::Config::figment(), &web())).unwrap();
        for (path, body) in [("/", "page"), ("/index.html", "page"), ("/render.js", "bundle"), ("/fonts/a.woff2", "font"), ("/pkg/simlab_wasm.js", "glue")] {
            assert_eq!(client.get(path).dispatch().into_string().as_deref(), Some(body), "{path}");
        }
        for path in ["/package.json", "/bun.lock", "/node_modules/x/index.js", "/apps/render/index.ts", "/docs.html", "/fonts/../package.json"] {
            assert_eq!(client.get(path).dispatch().status(), Status::NotFound, "{path}");
        }
    }
}
