//! The Rocket app both the `server` binary and the desktop window serve: the routes, the 404
//! catcher, the headers fairing and the static files. It moved here out of `bin/server.rs`
//! verbatim, behaviour-preserving, so the two front ends serve one API instead of two copies.
//!
//! Since issue #64 every response also carries [`CSP`] and `nosniff` (Rocket's default Shield
//! already sends `X-Frame-Options`; `frame-ancestors` is its modern form), and only the built
//! files are served (`files.rs`), not the whole `web/` tree.

use super::console::{Tail, console_impl};
use super::deploy::{DeployOutput, DeployRequest, deploy_impl};
use super::host::LocalPeer;
use super::logs::{LogsOutput, LogsRequest, logs_impl};
use super::progress::{Snapshot, progress_impl};
use super::simulate::{SimOutput, SimRequest, simulate_impl};
use rocket::fairing::{Fairing, Info, Kind};
use rocket::figment::Figment;
use rocket::response::status::Custom;
use rocket::serde::json::Json;
use rocket::{Build, Request, Response, Rocket, catch, catchers, get, post, routes};
use std::path::Path;

/// The Content-Security-Policy of every response, and of the desktop window (`tauri.conf.json`,
/// pinned equal by the desktop crate's tests). The pages load nothing from anywhere else; the
/// wasm needs `'wasm-unsafe-eval'` to compile; no one may frame them.
pub const CSP: &str =
    "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; object-src 'none'; base-uri 'self'; frame-ancestors 'none'";

struct HeadersFairing;

#[rocket::async_trait]
impl Fairing for HeadersFairing {
    fn info(&self) -> Info {
        Info {
            name: "No-Cache and Security Headers",
            kind: Kind::Response,
        }
    }

    async fn on_response<'r>(&self, _request: &'r Request<'_>, response: &mut Response<'r>) {
        response.set_raw_header(
            "Cache-Control",
            "no-store, no-cache, must-revalidate, max-age=0",
        );
        response.set_raw_header("Pragma", "no-cache");
        response.set_raw_header("Expires", "0");
        response.set_raw_header("Content-Security-Policy", CSP);
        response.set_raw_header("X-Content-Type-Options", "nosniff");
    }
}

#[get("/health")]
fn health() -> &'static str {
    "OK"
}

/// What this host can do that the page cannot tell for itself (#6): whether it has a source
/// checkout to bring a fleet up from. An installed app has none, and the page then hides Deploy
/// and Logs as the static page does (`web/lib/staticmode.ts`).
#[derive(Debug, serde::Serialize, PartialEq)]
#[serde(crate = "rocket::serde")]
pub struct HostInfo {
    pub checkout: bool,
}

/// [`HostInfo`] for a process whose checkout is `root`.
pub fn host_info(root: Option<&Path>) -> HostInfo {
    HostInfo { checkout: root.is_some() }
}

#[get("/host")]
fn this_host() -> Json<HostInfo> {
    Json(host_info(crate::fidelity::checkout::root().as_deref()))
}

#[catch(404)]
fn not_found() -> &'static str {
    "404 Not Found"
}

/// Fallible since S-53: a `cloud` run can fail for reasons the panel has to show —
/// no bridge binary, a fleet that never became healthy, a queue that refused.
#[post("/simulate", format = "json", data = "<req>")]
fn simulate(req: Json<SimRequest>) -> Result<Json<SimOutput>, Custom<String>> {
    simulate_impl(req)
}

/// The fleet lifecycle (S-106a). Deliberately NOT atomic: `up` leaves a fleet running and
/// the caller owes a `down`, which is what makes a deploy tab possible at all.
#[post("/deploy", format = "json", data = "<req>")]
fn deploy(req: Json<DeployRequest>) -> Result<Json<DeployOutput>, Custom<String>> {
    deploy_impl(req)
}

/// What a run's containers said, read back from S-103's archive (S-107a). NOT a fifth deploy
/// verb: it changes nothing, and it answers with the whole fleet gone — the bridge archives
/// them under `target/fleet/archive` at teardown, which outlives the fleet.
#[post("/logs", format = "json", data = "<req>")]
fn logs(req: Json<LogsRequest>) -> Result<Json<LogsOutput>, Custom<String>> {
    logs_impl(req)
}

/// What the cloud run in this process is doing right now (S-164). A GET, because it asks about
/// this process rather than about a facility, and cheap enough to poll for hours: the numbers are
/// already here, so no container and no Postgres is touched. `graph=1` on the first poll only —
/// the facility does not change mid-run and its edge matrix is the largest thing in the answer.
/// Spell it `graph=true`: Rocket's bool takes `true`/`on`/`yes`, and `Option<bool>` reports an
/// unparseable value as ABSENT, so `graph=1` is a silent no (measured against a live fleet).
#[get("/progress?<graph>")]
fn progress(_local: LocalPeer, graph: Option<bool>) -> Json<Option<Snapshot>> {
    progress_impl(graph.unwrap_or(false))
}

/// What THIS process has printed (S-171) — the CLI half of the Logs view, and the peer of
/// `/api/logs`: that one reads the fleet's archive out of Postgres, this one reads the host's own
/// output out of memory, so it answers with no fleet up and for a local run too. `since` is the
/// previous answer's `next`, which is what makes a tail return only new lines; omit it to read
/// from the oldest line still held. Both this and `/progress` answer a local peer only, and no
/// one once `SIMLAB_ALLOW_HOSTS` exposes the server (`host::LocalPeer`, issue #65).
#[get("/console?<since>")]
fn console(_local: LocalPeer, since: Option<usize>) -> Json<Tail> {
    console_impl(since.unwrap_or(0))
}

/// The app on `figment`, serving the built files under `web` (`files.rs`). The caller chooses
/// the configuration (the server takes `Rocket.toml`, the desktop app an ephemeral loopback port).
pub fn build(figment: Figment, web: &Path) -> Rocket<Build> {
    build_with(figment, web, super::host::HostCheck::from_env())
}

/// [`build`] with the hosts it answers to given, not read from `SIMLAB_ALLOW_HOSTS`.
pub(super) fn build_with(figment: Figment, web: &Path, check: super::host::HostCheck) -> Rocket<Build> {
    let app = rocket::custom(figment)
        .mount("/", routes![health, super::host::foreign])
        .mount("/api", routes![simulate, deploy, logs, progress, console, this_host]);
    let app = super::files::mount(app, web).register("/", catchers![not_found]).attach(HeadersFairing);
    super::host::guard(app, check)
}

#[cfg(test)]
#[path = "apptests.rs"]
mod tests;
