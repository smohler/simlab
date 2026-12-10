//! An HONEST stub fleet: one HTTP queue, `net`'s task contract, and devices that
//! really serve one task at a time.
//!
//! Every other stub in this repo answers a fixed report, which is enough to pin the
//! wire format and useless for comparing timings. This one EXECUTES: it reads the
//! payload's `duration_min` / `transit_min` / `earliest_start_min`, reserves the
//! device on its own `Busy` calendar, and reports the stamps that reservation
//! implies. It is the fleet a perfect set of containers would be — which is the only
//! fleet a `local` run can be compared against.
//!
//! `Busy` is reused rather than restated on purpose: first fit over disjoint
//! intervals is the physics of "an instrument serves one dot at a time", and a second
//! hand-written copy here would be testing this file's arithmetic, not simtile's.
//!
//! ponytail: one connection, one request, one reply, single-threaded. The host blocks
//! on every round trip, so there is never a second request in flight; a threaded
//! queue would only be a slower way to serve the same sequence.

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use simlab::paths::Busy;
use simlab::transport::node_index;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

/// Simulated minute 0. Fixed so a reported stamp converts back to a known minute.
pub fn epoch() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z").expect("literal").with_timezone(&Utc)
}

/// Real milliseconds per simulated minute. 1000 puts one simulated minute on a whole
/// second, so any INTEGER minute is an exact number of milliseconds — see `main.rs`
/// on why the fixture is integer-timed.
pub const FACTOR: f64 = 1000.0;

/// A fleet whose devices never fail: every task is served. Serves one submit and one
/// status poll per operation, for as many as the run makes; the thread parks in `accept`
/// when the run ends, and the process exiting is what closes it.
pub fn honest(nodes: usize) -> String {
    spawn(nodes, 0.0, 0)
}

/// A fleet whose devices draw their OWN failures (behavior 3, S-55..S-58): each refuses
/// a task with probability `rate` from `seed`, its own stream, with no reference to the
/// host's rng. That is why `local` and `cloud` cannot be compared pairwise above 0 — the
/// two runs fail different tasks at different moments, by design — and why S-65 compares
/// distributions instead.
pub fn fallible(nodes: usize, rate: f64, seed: u64) -> String {
    spawn(nodes, rate, seed)
}

fn spawn(nodes: usize, rate: f64, seed: u64) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", listener.local_addr().expect("addr"));
    std::thread::spawn(move || {
        let mut fleet = Fleet::new(nodes, rate, seed);
        while let Ok((mut sock, _)) = listener.accept() {
            let request = read_request(&mut sock);
            let reply = fleet.answer(&request);
            let _ = sock.write_all(reply.as_bytes());
        }
    });
    url
}

struct Fleet {
    busy: Busy,
    /// task_id -> the stamps that task's device produced, or `None` if it refused.
    done: HashMap<String, Option<(f64, f64)>>,
    rate: f64,
    rng: StdRng,
}

impl Fleet {
    fn new(nodes: usize, rate: f64, seed: u64) -> Self {
        let (busy, done) = (Busy::new(nodes), HashMap::new());
        Self { busy, done, rate, rng: StdRng::seed_from_u64(seed) }
    }

    fn answer(&mut self, request: &str) -> String {
        if request.starts_with("POST ") {
            self.accept(request);
            // 202, which is what `/tasks/submit/batch` really answers (S-115, S-181).
            return "HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                .to_string();
        }
        let id = task_id_of(request);
        match *self.done.get(&id).expect("a status poll for an unsubmitted task") {
            Some((start, end)) => json(&report(&id, start, end)),
            None => json(&refusal(&id)),
        }
    }

    /// The whole ROUND the host posted (S-181), in the order it was submitted — which is the
    /// order the devices see, so serving them in it is what keeps this fleet honest.
    fn accept(&mut self, request: &str) {
        for task in tasks_of(&body_of(request)) {
            self.take(&task);
        }
    }

    /// The device does the work: draw its own luck, then — if it holds — wait for the
    /// dot, wait for the instrument, run for exactly the duration it was TOLD (S-38),
    /// and remember when it did. A refusal books nothing: no work happened.
    fn take(&mut self, task: &str) {
        let id = field_str(task, "task_id");
        if self.rng.r#gen_bool(self.rate) {
            self.done.insert(id, None);
            return;
        }
        // `device_id`, not `client_id`: since S-115 the host posts the QUEUE's
        // `TaskAssignment`, and that is its name for the same value.
        let node = node_index(&field_str(task, "device_id")).expect("a device id");
        let (start, end) = self.serve(node, &field_str(task, "payload"));
        self.done.insert(id, Some((start, end)));
    }

    fn serve(&mut self, node: usize, payload: &str) -> (f64, f64) {
        let (transit, duration) = (minutes(payload, "transit_min"), minutes(payload, "duration_min"));
        let arrive = minutes(payload, "earliest_start_min") + transit;
        let start = self.busy.first_fit(node, arrive, duration);
        self.busy.book(node, start, start + duration);
        (start, start + duration)
    }
}

/// What a refusing device says: net's `failed` status, no stamps, and its own reason.
fn refusal(id: &str) -> String {
    format!(
        "{{\"task_id\":\"{id}\",\"workflow_id\":\"wf\",\"status\":\"failed\",\
         \"error\":\"device drew its own failure\",\"started_at\":null,\"completed_at\":null}}"
    )
}

fn report(id: &str, start: f64, end: f64) -> String {
    format!(
        "{{\"task_id\":\"{id}\",\"workflow_id\":\"wf\",\"status\":\"completed\",\"error\":null,\
         \"started_at\":\"{}\",\"completed_at\":\"{}\"}}",
        stamp(start),
        stamp(end)
    )
}

/// Simulated minutes -> RFC3339. `as i64` is exact for an integer-minute fixture at
/// `FACTOR = 1000`; a fractional minute would be truncated to the millisecond here,
/// which is the wire's resolution and the reason the fixture is integer-timed.
fn stamp(min: f64) -> String {
    let at = epoch() + TimeDelta::milliseconds((min * FACTOR) as i64);
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn json(body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}

/// `GET /tasks/{id}/status` -> `{id}`.
fn task_id_of(request: &str) -> String {
    let path = request.split_whitespace().nth(1).expect("a request target");
    path.trim_start_matches("/tasks/").trim_end_matches("/status").to_string()
}

fn body_of(request: &str) -> String {
    request.split_once("\r\n\r\n").expect("a body").1.to_string()
}

/// The array of tasks a submission carries, one JSON object each. Split on the object
/// boundary rather than parsed, for the same reason [`field_str`] is hand-rolled: `shared`'s
/// `TaskAssignment` is behind the `cloud` feature this test does not link. Safe for THIS
/// contract — the only nested object is `payload`, which travels as an escaped string and so
/// never contains the `},{` boundary.
fn tasks_of(body: &str) -> Vec<String> {
    body.trim()
        .trim_matches(['[', ']'])
        .split("},{")
        .map(|task| format!("{{{}}}", task.trim_matches(['{', '}'])))
        .collect()
}

/// One string field out of flat JSON, unescaped. Hand-rolled rather than serde: the
/// `TaskAssignment` type is `shared`'s, and `shared` is behind the `cloud` feature of
/// a crate this test only links as a library.
fn field_str(json: &str, key: &str) -> String {
    let at = json.find(&format!("\"{key}\":\"")).unwrap_or_else(|| panic!("no {key} in {json}"));
    let rest = &json[at + key.len() + 4..];
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push(chars.next().expect("a trailing escape")),
            '"' => break,
            c => out.push(c),
        }
    }
    out
}

fn minutes(payload: &str, key: &str) -> f64 {
    let at = payload.find(&format!("\"{key}\":")).unwrap_or_else(|| panic!("no {key}"));
    let rest = &payload[at + key.len() + 3..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    rest[..end].trim().parse().unwrap_or_else(|e| panic!("{key} is not a number: {e}"))
}

/// Headers plus exactly `Content-Length` bytes of body.
fn read_request(sock: &mut TcpStream) -> String {
    let mut buf = vec![0u8; 8192];
    let mut filled = 0;
    loop {
        let n = sock.read(&mut buf[filled..]).expect("read");
        assert!(n > 0, "the client closed before finishing its request");
        filled += n;
        let text = String::from_utf8_lossy(&buf[..filled]).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n")
            && body.len() >= content_length(head)
        {
            return text;
        }
    }
}

fn content_length(head: &str) -> usize {
    head.lines()
        .find(|l| l.to_ascii_lowercase().starts_with("content-length:"))
        .and_then(|l| l.split(':').nth(1))
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0)
}
