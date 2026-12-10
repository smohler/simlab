//! The server answers to loopback only (issue #63). It has no login by design, so the only thing
//! between a web page and `POST /api/deploy` (docker, and a container holding the docker socket)
//! is that nothing but this machine can reach it. Two holes closed here:
//!
//! - **DNS rebinding.** A page on `evil.example` whose name is made to resolve to 127.0.0.1 is
//!   same-origin with the server and can call every route. Its requests still carry
//!   `Host: evil.example:3030`, so [`HostCheck`] answers every request whose `Host` is not
//!   `127.0.0.1`, `localhost` or `[::1]` on the bound port with 403, before any route runs. A
//!   request with NO `Host` is let through: every browser sends one, so it is not a page.
//! - **A public bind.** `ROCKET_ADDRESS=0.0.0.0` silently overrode the loopback address in
//!   `Rocket.toml`. Launch is now refused on a non-loopback address unless
//!   `SIMLAB_ALLOW_HOSTS` names the hosts it is to answer to, which is both the opt-in and the
//!   list the Host check then accepts besides loopback.
//!
//! No custom request header is required on POST: every POST route takes JSON, which a
//! cross-origin page can only send after a CORS preflight, and this server answers none.

use rocket::fairing::{self, Fairing, Info, Kind};
use rocket::http::uri::Origin;
use rocket::http::{Method, Status};
use rocket::request::{FromRequest, Outcome};
use rocket::response::status::Custom;
use rocket::{Build, Data, Request, Rocket, get};
use std::net::IpAddr;

/// The variable that names the extra hosts, comma-separated, and allows a non-loopback bind.
pub const ALLOW_HOSTS: &str = "SIMLAB_ALLOW_HOSTS";

const LOOPBACK: [&str; 3] = ["127.0.0.1", "localhost", "[::1]"];

/// Where a request from a foreign host is sent instead of where it asked to go.
const FOREIGN: &str = "/__simlab/foreign-host";

/// The request fairing and the launch check, with the hosts accepted besides loopback.
pub struct HostCheck {
    extra: Vec<String>,
}

impl HostCheck {
    /// Loopback, plus whatever [`ALLOW_HOSTS`] names.
    pub fn from_env() -> Self {
        Self::with(std::env::var(ALLOW_HOSTS).unwrap_or_default().split(',').map(str::trim))
    }

    pub(super) fn with<'a>(extra: impl Iterator<Item = &'a str>) -> Self {
        Self { extra: extra.filter(|h| !h.is_empty()).map(str::to_ascii_lowercase).collect() }
    }

    /// Whether a request carrying `host` reached the server on `port` honestly.
    fn allows(&self, host: Option<&str>, port: u16) -> bool {
        let Some(host) = host else { return true };
        let (name, at) = split(&host.to_ascii_lowercase());
        let known = LOOPBACK.contains(&name.as_str()) || self.extra.contains(&name);
        known && at.map_or(port == 80, |p| p == port.to_string())
    }

    /// Refused unless `address` is loopback or hosts were named for it.
    fn bind(&self, address: IpAddr) -> Result<(), String> {
        if address.is_loopback() || !self.extra.is_empty() {
            return Ok(());
        }
        Err(format!(
            "refusing to serve on {address}: this server has no login and must stay on loopback (127.0.0.1); \
             set {ALLOW_HOSTS} to the host names it should answer to if you really mean to expose it"
        ))
    }
}

/// `name[:port]`, with an IPv6 literal kept in its brackets.
fn split(host: &str) -> (String, Option<String>) {
    let cut = if host.starts_with('[') { host.find("]:").map(|i| i + 1) } else { host.rfind(':') };
    match cut {
        Some(i) => (host[..i].to_string(), Some(host[i + 1..].to_string())),
        None => (host.to_string(), None),
    }
}

#[rocket::async_trait]
impl Fairing for HostCheck {
    fn info(&self) -> Info {
        Info { name: "Loopback host only", kind: Kind::Ignite | Kind::Request }
    }

    async fn on_ignite(&self, rocket: Rocket<Build>) -> fairing::Result {
        let address = rocket.figment().extract_inner::<IpAddr>("address").unwrap_or(IpAddr::from([0, 0, 0, 0]));
        let Err(why) = self.bind(address) else { return Ok(rocket) };
        crate::journal::say(why);
        Err(rocket)
    }

    async fn on_request(&self, req: &mut Request<'_>, _: &mut Data<'_>) {
        if !self.allows(req.headers().get_one("Host"), req.rocket().config().port) {
            req.set_method(Method::Get);
            req.set_uri(Origin::parse(FOREIGN).expect("a valid path"));
        }
    }
}

/// A request whose PEER is this machine, on a server that is not exposed (issue #65).
/// `/api/console` holds the whole process's output, absolute paths included, and
/// `/api/progress` the running cloud run: on the default loopback bind every peer is local, so
/// nothing changes. The peer, not `Host`, because any non-browser client can write
/// `Host: localhost`. A request with no known peer is refused.
///
/// Once `SIMLAB_ALLOW_HOSTS` names a host both routes answer 403 to EVERY caller: the usual way
/// to expose this server is a reverse proxy on the same machine, whose requests all arrive from
/// 127.0.0.1 (and often with `Host` rewritten to it), so neither the peer nor `Host` can tell a
/// remote caller from a local one there.
pub struct LocalPeer;

/// Whether hosts were named, so the server may be reached from elsewhere through a proxy.
struct Exposed(bool);

/// `app` with the Host check attached and what [`LocalPeer`] needs to know of it.
pub fn guard(app: Rocket<Build>, check: HostCheck) -> Rocket<Build> {
    app.manage(Exposed(!check.extra.is_empty())).attach(check)
}

#[rocket::async_trait]
impl<'r> FromRequest<'r> for LocalPeer {
    type Error = ();

    async fn from_request(req: &'r Request<'_>) -> Outcome<Self, ()> {
        let local = req.remote().is_some_and(|peer| peer.ip().is_loopback());
        let exposed = req.rocket().state::<Exposed>().is_none_or(|e| e.0);
        if local && !exposed { Outcome::Success(LocalPeer) } else { Outcome::Error((Status::Forbidden, ())) }
    }
}

/// What a request from a foreign host gets.
#[get("/__simlab/foreign-host")]
pub fn foreign() -> Custom<&'static str> {
    Custom(Status::Forbidden, "this server answers only to 127.0.0.1, localhost or [::1] on its own port")
}

// Inline: `serverlib/` is near its file limit.
#[cfg(test)]
mod tests {
    use super::*;
    use rocket::http::Header;
    use rocket::local::blocking::Client;

    fn client() -> Client {
        let app = crate::serverlib::app::build(rocket::Config::figment(), &std::env::temp_dir());
        Client::tracked(app).expect("valid app")
    }

    fn health_from(client: &Client, host: &str) -> Status {
        client.get("/health").header(Header::new("Host", host.to_string())).dispatch().status()
    }

    /// A rebinding page's own name is refused before any route runs; loopback on the bound
    /// port is served. Before the fix every one of these answered 200.
    #[test]
    fn a_foreign_host_is_refused_and_loopback_served() {
        let client = client();
        let port = client.rocket().config().port;
        for host in ["127.0.0.1", "localhost", "[::1]", "LocalHost"] {
            assert_eq!(health_from(&client, &format!("{host}:{port}")), Status::Ok, "{host}");
        }
        for host in ["evil.example:{port}", "127.0.0.1:1", "localhost", "127.0.0.1.evil.example:{port}", "[::1]evil:{port}"] {
            assert_eq!(health_from(&client, &host.replace("{port}", &port.to_string())), Status::Forbidden, "{host}");
        }
    }

    /// A refused POST never reaches its route: a deploy from a foreign host is a 403, not a run.
    #[test]
    fn a_foreign_post_never_reaches_its_route() {
        let client = client();
        let post = client.post("/api/deploy").header(Header::new("Host", "evil.example:3030")).json(&serde_json::json!({"action": "status"}));
        let response = post.dispatch();
        assert_eq!(response.status(), Status::Forbidden);
    }

    /// Issue #65: the process's output and the cloud run answer a local peer only. Before the
    /// fix a remote peer got both.
    #[test]
    fn console_and_progress_answer_a_local_peer_only() {
        let client = client();
        for path in ["/api/console", "/api/progress"] {
            let from = |ip: [u8; 4]| client.get(path).remote(std::net::SocketAddr::from((ip, 50_000))).dispatch().status();
            assert_eq!(from([127, 0, 0, 1]), Status::Ok, "{path}");
            assert_eq!(from([203, 0, 113, 7]), Status::Forbidden, "{path}");
        }
    }

    /// With hosts named, a local peer is refused too: behind a reverse proxy on this machine
    /// every request arrives from 127.0.0.1. Before the review fix both routes answered it.
    #[test]
    fn console_and_progress_are_off_once_hosts_are_named() {
        let named = HostCheck::with(["lab.example"].into_iter());
        let app = crate::serverlib::app::build_with(rocket::Config::figment(), &std::env::temp_dir(), named);
        let client = Client::tracked(app).expect("valid app");
        let port = client.rocket().config().port;
        for path in ["/api/console", "/api/progress"] {
            let local = client.get(path).remote(std::net::SocketAddr::from(([127, 0, 0, 1], 50_000)));
            let status = local.header(Header::new("Host", format!("127.0.0.1:{port}"))).dispatch().status();
            assert_eq!(status, Status::Forbidden, "{path}");
        }
    }

    /// A public address is refused unless hosts were named for it.
    #[test]
    fn a_public_bind_needs_named_hosts() {
        let none = HostCheck::with(std::iter::empty());
        assert!(none.bind(IpAddr::from([0, 0, 0, 0])).unwrap_err().contains(ALLOW_HOSTS));
        assert_eq!(none.bind(IpAddr::from([127, 0, 0, 1])), Ok(()));
        let named = HostCheck::with(["Lab.example", " "].into_iter());
        assert_eq!(named.bind(IpAddr::from([0, 0, 0, 0])), Ok(()));
        assert!(named.allows(Some("lab.example:3030"), 3030) && !named.allows(Some("evil.example:3030"), 3030));
    }

    /// `ROCKET_ADDRESS=0.0.0.0` (here, the same key in the figment) stops the launch.
    #[test]
    fn the_app_will_not_ignite_on_a_public_address() {
        let figment = rocket::Config::figment().merge(("address", "0.0.0.0"));
        let app = crate::serverlib::app::build(figment, &std::env::temp_dir());
        // Rocket's `Error` panics on drop unless inspected, so its kind is read.
        let Err(error) = Client::tracked(app) else { panic!("a public bind must not start") };
        assert!(matches!(error.kind(), rocket::error::ErrorKind::FailedFairings(_)), "{error:?}");
    }
}
